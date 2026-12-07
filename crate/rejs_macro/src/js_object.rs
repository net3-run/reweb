//! `#[js_object]`: layout checks and inline-slot offsets for GC objects.
//!
//! An object is a `#[repr(C)]` structure with a fixed header, an optional
//! fixed payload and an array of inline slots as its final field. The macro
//! verifies that layout at compile time and emits constants plus zero-cost
//! slice accessors, so object code never hard-codes field offsets.
//!
//! The final field is the slot array. It may be marked explicitly with
//! `#[js(slot)]`; a marked field must still be last so that the slots form
//! the object's variable tail. Slot elements must be non-zero sized, normally
//! `Value`; a zero-sized element is rejected at compile time because its
//! offsets would all collapse to the same address.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{
  Attribute, Error, Field, Index, ItemStruct, Meta, Result, Token, Type, punctuated::Punctuated,
};

pub(crate) fn expand(attr: TokenStream, item: TokenStream) -> Result<TokenStream> {
  if !attr.is_empty() {
    return Err(Error::new_spanned(
      attr,
      "js_object does not take arguments; use #[js(slot)] on the slot field",
    ));
  }
  let mut item: ItemStruct = syn::parse2(item)?;
  let (has_repr_c, has_packed) = repr_flag(&item.attrs)?;
  if !has_repr_c {
    return Err(Error::new_spanned(
      &item.ident,
      "js_object requires #[repr(C)] to guarantee a stable field layout",
    ));
  }
  if has_packed {
    return Err(Error::new_spanned(
      &item.ident,
      "#[repr(packed)] is not supported: inline slots must stay aligned",
    ));
  }

  let slot_index = locate_slot(&item)?;
  let field = item
    .fields
    .iter()
    .nth(slot_index)
    .expect("slot index points at an existing field");
  let Type::Array(array) = &field.ty else {
    return Err(Error::new_spanned(
      &field.ty,
      "the inline slot field must be an array such as [Value; N]",
    ));
  };
  let elem = (*array.elem).clone();
  let len = array.len.clone();
  let member = member_token(field, slot_index);

  for field in item.fields.iter_mut() {
    field.attrs.retain(|attr| !attr.path().is_ident("js"));
  }

  let name = &item.ident;
  let generics = &item.generics;
  let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();

  // A zero-sized slot element makes every inline slot share one address, so
  // the offset maths would silently collapse to zero width. A concrete layout
  // is rejected eagerly; when the element may mention a generic parameter the
  // assertion lives in `INLINE_SLOT_SIZE`, evaluated per instantiation.
  let concrete = generics.params.is_empty();
  let eager_size_check = if concrete {
    quote! {
      const _: () = assert!(::core::mem::size_of::<#elem>() > 0);
    }
  } else {
    quote!()
  };
  let size_expr = if concrete {
    quote!(size_of::<#elem>())
  } else {
    quote!({
      assert!(::core::mem::size_of::<#elem>() > 0);
      size_of::<#elem>()
    })
  };

  Ok(quote! {
    #item

    const _: () = {
      #eager_size_check
      use ::core::mem::{offset_of, size_of};
      impl #impl_generics #name #ty_generics #where_clause {
        /// Byte offset from the object start to the first inline slot.
        pub const INLINE_SLOT_START: usize = offset_of!(Self, #member);

        /// Size in bytes of one inline slot. A zero-sized element is rejected
        /// at compile time.
        pub const INLINE_SLOT_SIZE: usize = #size_expr;

        /// Number of inline slots stored in the object tail.
        pub const INLINE_SLOT_COUNT: usize = #len;

        /// Byte offset one past the last inline slot.
        pub const INLINE_SLOT_END: usize =
          Self::INLINE_SLOT_START + Self::INLINE_SLOT_SIZE * Self::INLINE_SLOT_COUNT;

        /// Total size in bytes of the object, including trailing padding.
        pub const SIZE: usize = size_of::<Self>();

        /// Zero-cost view of the inline slots.
        #[inline(always)]
        pub fn inline_slot_li(&self) -> &[#elem] {
          &self.#member
        }

        /// Zero-cost mutable view of the inline slots.
        #[inline(always)]
        pub fn inline_slot_li_mut(&mut self) -> &mut [#elem] {
          &mut self.#member
        }

        /// Borrow one inline slot, or `None` when the index is out of range.
        #[inline(always)]
        pub fn inline_slot_at(&self, index: usize) -> Option<&#elem> {
          self.inline_slot_li().get(index)
        }

        /// Mutably borrow one inline slot, or `None` when out of range.
        #[inline(always)]
        pub fn inline_slot_at_mut(&mut self, index: usize) -> Option<&mut #elem> {
          self.inline_slot_li_mut().get_mut(index)
        }

        /// Byte offset of one inline slot, or `None` when out of range.
        pub const fn inline_slot_offset(index: usize) -> Option<usize> {
          if index < Self::INLINE_SLOT_COUNT {
            Some(Self::INLINE_SLOT_START + index * Self::INLINE_SLOT_SIZE)
          } else {
            None
          }
        }

        /// True when `offset` falls inside the inline slot area.
        pub const fn is_inline_slot_offset(offset: usize) -> bool {
          offset.wrapping_sub(Self::INLINE_SLOT_START)
            < Self::INLINE_SLOT_SIZE * Self::INLINE_SLOT_COUNT
        }
      }
    };
  })
}

/// Read `repr` flags, returning `(has_repr_c, has_packed)`.
fn repr_flag(attr_li: &[Attribute]) -> Result<(bool, bool)> {
  let mut has_repr_c = false;
  let mut has_packed = false;
  for attr in attr_li {
    if !attr.path().is_ident("repr") {
      continue;
    }
    let meta_li = attr.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)?;
    for meta in meta_li {
      if meta.path().is_ident("C") {
        has_repr_c = true;
      } else if meta.path().is_ident("packed") {
        has_packed = true;
      }
    }
  }
  Ok((has_repr_c, has_packed))
}

/// Find the inline slot field: an explicit `#[js(slot)]`, else the last field.
fn locate_slot(item: &ItemStruct) -> Result<usize> {
  let last_index = item
    .fields
    .len()
    .checked_sub(1)
    .ok_or_else(|| Error::new_spanned(&item.ident, "js_object requires at least one field"))?;
  let mut marked: Option<(usize, &Field)> = None;
  for (index, field) in item.fields.iter().enumerate() {
    if has_slot_marker(&field.attrs)? {
      if marked.is_some() {
        return Err(Error::new_spanned(
          field,
          "only one field may be marked with #[js(slot)]",
        ));
      }
      marked = Some((index, field));
    }
  }
  match marked {
    Some((index, field)) if index != last_index => Err(Error::new_spanned(
      field,
      "the inline slot field must be the last field",
    )),
    Some((index, _)) => Ok(index),
    None => Ok(last_index),
  }
}

fn has_slot_marker(attr_li: &[Attribute]) -> Result<bool> {
  let mut marked = false;
  for attr in attr_li {
    if !attr.path().is_ident("js") {
      continue;
    }
    attr.parse_nested_meta(|meta| {
      if meta.path.is_ident("slot") {
        marked = true;
        Ok(())
      } else {
        Err(meta.error("unsupported js option; expected `slot`"))
      }
    })?;
  }
  Ok(marked)
}

/// Tokens naming the field for `offset_of!` and field access.
fn member_token(field: &Field, index: usize) -> TokenStream {
  match &field.ident {
    Some(ident) => quote!(#ident),
    None => {
      let index = Index::from(index);
      quote!(#index)
    }
  }
}
