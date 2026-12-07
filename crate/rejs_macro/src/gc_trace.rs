//! `#[derive(GcTrace)]`: zero-vtable GC tracing for object layouts.
//!
//! The derive inspects every field of a structure or enum and emits a static
//! `trace` implementation that visits exactly the fields holding GC pointers.
//! Because the implementation is monomorphised per type, the collector never
//! needs a virtual table to walk an object.
//!
//! For types that are not managed by the nursery, or that intentionally carry
//! a finalizer, `#[gc(allow_finalizer)]` disables the compile-time
//! `needs_drop` assertion.

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{
  Attribute, Data, DataEnum, DeriveInput, Error, Field, Fields, GenericArgument, Ident, Index,
  Path, PathArguments, Result, Type, parse_quote,
};

/// Default crate that provides the trace trait and the tracer type.
fn default_krate() -> Path {
  parse_quote!(::rejs_gc)
}

/// Container-level `#[gc(..)]` options.
struct Config {
  krate: Path,
  allow_finalizer: bool,
}

/// How one field participates in tracing.
#[derive(Clone, Copy, PartialEq, Eq)]
enum FieldMark {
  Auto,
  Trace,
  Skip,
}

pub(crate) fn expand(input: TokenStream) -> Result<TokenStream> {
  let input: DeriveInput = syn::parse2(input)?;
  let config = parse_config(&input.attrs)?;
  let name = &input.ident;
  let generics = &input.generics;
  let type_param_li: Vec<Ident> = generics
    .type_params()
    .map(|param| param.ident.clone())
    .collect();
  let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();

  let body = match &input.data {
    Data::Struct(data) => struct_body(&data.fields, &type_param_li)?,
    Data::Enum(data) => enum_body(data, &type_param_li)?,
    Data::Union(_) => {
      return Err(Error::new_spanned(
        name,
        "GcTrace cannot be derived for unions",
      ));
    }
  };

  let (const_check, method_check, needs_drop_use) = if config.allow_finalizer {
    (quote!(), quote!(), quote!())
  } else if generics.params.is_empty() {
    (
      quote!(assert!(!needs_drop::<#name>());),
      quote!(),
      quote!(
        use ::core::mem::needs_drop;
      ),
    )
  } else {
    // Generic parameters rule out a module-level constant, so the assertion
    // is evaluated per monomorphisation during code generation.
    (
      quote!(),
      quote! {
        const {
          assert!(!needs_drop::<Self>());
        }
      },
      quote!(
        use ::core::mem::needs_drop;
      ),
    )
  };

  // An uninhabited type or a type without pointer fields needs no visits.
  let (tracer_ident, body) = if body.is_empty() {
    (quote!(_tracer), body)
  } else {
    (quote!(tracer), body)
  };

  let krate = &config.krate;
  Ok(quote! {
    const _: () = {
      use #krate::{GcTrace, Tracer};
      #needs_drop_use
      #const_check
      #[automatically_derived]
      impl #impl_generics GcTrace for #name #ty_generics #where_clause {
        #[inline]
        fn trace(&self, #tracer_ident: &mut Tracer) {
          #method_check
          #body
        }
      }
    };
  })
}

fn parse_config(attr_li: &[Attribute]) -> Result<Config> {
  let mut config = Config {
    krate: default_krate(),
    allow_finalizer: false,
  };
  for attr in attr_li {
    if !attr.path().is_ident("gc") {
      continue;
    }
    attr.parse_nested_meta(|meta| {
      if meta.path.is_ident("crate") {
        config.krate = meta.value()?.parse()?;
        Ok(())
      } else if meta.path.is_ident("allow_finalizer") {
        config.allow_finalizer = true;
        Ok(())
      } else {
        Err(meta.error("unsupported gc option; expected `crate` or `allow_finalizer`"))
      }
    })?;
  }
  Ok(config)
}

fn field_mark(attr_li: &[Attribute]) -> Result<FieldMark> {
  let mut mark: Option<FieldMark> = None;
  for attr in attr_li {
    if !attr.path().is_ident("gc") {
      continue;
    }
    attr.parse_nested_meta(|meta| {
      let next = if meta.path.is_ident("trace") {
        FieldMark::Trace
      } else if meta.path.is_ident("skip") {
        FieldMark::Skip
      } else {
        return Err(meta.error("unsupported field gc option; expected `trace` or `skip`"));
      };
      match mark {
        Some(current) if current != next => Err(meta.error("conflicting gc options on one field")),
        Some(_) => Ok(()),
        None => {
          mark = Some(next);
          Ok(())
        }
      }
    })?;
  }
  Ok(mark.unwrap_or(FieldMark::Auto))
}

/// True when the type is literally `GcPtr<..>` or `Value`.
fn is_direct_gc_field(ty: &Type) -> bool {
  let Type::Path(path) = ty else {
    return false;
  };
  path
    .path
    .segments
    .last()
    .is_some_and(|segment| segment.ident == "GcPtr" || segment.ident == "Value")
}

/// True when the type is a bare type parameter such as the `T` in
/// `struct Holder<T> { value: T }`.
fn is_bare_type_param(ty: &Type, type_param_li: &[Ident]) -> bool {
  let Type::Path(path) = ty else {
    return false;
  };
  if path.qself.is_some() || path.path.leading_colon.is_some() {
    return false;
  }
  let mut segment_li = path.path.segments.iter();
  let Some(segment) = segment_li.next() else {
    return false;
  };
  segment_li.next().is_none()
    && matches!(segment.arguments, PathArguments::None)
    && type_param_li.iter().any(|param| param == &segment.ident)
}

/// True when a GC pointer hides anywhere inside the type (for example
/// `Option<GcPtr<T>>`). Such fields cannot be traced implicitly. Phantom
/// markers are zero-sized and never own a pointer, so they are ignored.
fn contains_gc_field(ty: &Type) -> bool {
  match ty {
    Type::Path(path) => {
      let Some(segment) = path.path.segments.last() else {
        return false;
      };
      if segment.ident == "PhantomData" || segment.ident == "PhantomPinned" {
        return false;
      }
      if is_direct_gc_field(ty) {
        return true;
      }
      match &segment.arguments {
        PathArguments::AngleBracketed(angle) => angle.args.iter().any(|arg| match arg {
          GenericArgument::Type(inner) => contains_gc_field(inner),
          GenericArgument::AssocType(assoc) => contains_gc_field(&assoc.ty),
          _ => false,
        }),
        _ => false,
      }
    }
    Type::Array(array) => contains_gc_field(&array.elem),
    Type::Slice(slice) => contains_gc_field(&slice.elem),
    Type::Paren(paren) => contains_gc_field(&paren.elem),
    Type::Group(group) => contains_gc_field(&group.elem),
    Type::Reference(reference) => contains_gc_field(&reference.elem),
    Type::Ptr(pointer) => contains_gc_field(&pointer.elem),
    Type::Tuple(tuple) => tuple.elems.iter().any(contains_gc_field),
    _ => false,
  }
}

/// Trace only the direct GC pointer types, descending into arrays.
fn auto_trace(expr: TokenStream, ty: &Type, depth: usize) -> Option<TokenStream> {
  if is_direct_gc_field(ty) {
    return Some(quote!(GcTrace::trace(#expr, tracer);));
  }
  if let Type::Array(array) = ty {
    let slot = format_ident!("__slot_{}", depth);
    let inner = auto_trace(quote!(#slot), &array.elem, depth + 1)?;
    return Some(quote! {
      for #slot in (#expr).iter() {
        #inner
      }
    });
  }
  None
}

/// Trace a field the caller annotated with `#[gc(trace)]`. Arrays are visited
/// element by element so a wrapper type only needs a trace implementation,
/// not an implementation for the whole array.
fn forced_trace(expr: TokenStream, ty: &Type, depth: usize) -> TokenStream {
  if let Type::Array(array) = ty {
    let slot = format_ident!("__slot_{}", depth);
    let inner = forced_trace(quote!(#slot), &array.elem, depth + 1);
    quote! {
      for #slot in (#expr).iter() {
        #inner
      }
    }
  } else {
    quote!(GcTrace::trace(#expr, tracer);)
  }
}

/// Decide how to visit a field, rejecting unannotated generic fields and
/// hidden GC pointers that were not annotated explicitly.
fn field_stmt(
  expr: TokenStream,
  field: &Field,
  type_param_li: &[Ident],
) -> Result<Option<TokenStream>> {
  match field_mark(&field.attrs)? {
    FieldMark::Skip => Ok(None),
    FieldMark::Trace => Ok(Some(forced_trace(expr, &field.ty, 0))),
    FieldMark::Auto => {
      if let Some(stmt) = auto_trace(expr, &field.ty, 0) {
        Ok(Some(stmt))
      } else if is_bare_type_param(&field.ty, type_param_li) {
        Err(Error::new_spanned(
          &field.ty,
          "a generic field is never traced automatically; annotate it with \
           #[gc(trace)] (and bound the parameter by the trace trait) or #[gc(skip)]",
        ))
      } else if contains_gc_field(&field.ty) {
        Err(Error::new_spanned(
          &field.ty,
          "GC pointer is hidden inside this type; annotate it with #[gc(trace)] \
           (the wrapper must implement the trace trait) or #[gc(skip)]",
        ))
      } else {
        Ok(None)
      }
    }
  }
}

fn struct_body(fields: &Fields, type_param_li: &[Ident]) -> Result<TokenStream> {
  let mut stmt_li = Vec::new();
  for (index, field) in fields.iter().enumerate() {
    let expr = match &field.ident {
      Some(ident) => quote!(&self.#ident),
      None => {
        let index = Index::from(index);
        quote!(&self.#index)
      }
    };
    if let Some(stmt) = field_stmt(expr, field, type_param_li)? {
      stmt_li.push(stmt);
    }
  }
  Ok(quote!(#(#stmt_li)*))
}

fn enum_body(data: &DataEnum, type_param_li: &[Ident]) -> Result<TokenStream> {
  if data.variants.is_empty() {
    return Ok(quote!());
  }
  let mut arm_li = Vec::new();
  for variant in &data.variants {
    let variant_ident = &variant.ident;
    let mut stmt_li = Vec::new();
    let pattern = match &variant.fields {
      Fields::Unit => quote!(Self::#variant_ident),
      Fields::Named(named) => {
        let mut field_pat_li = Vec::new();
        for (index, field) in named.named.iter().enumerate() {
          let field_ident = field.ident.as_ref().expect("named fields carry idents");
          let binding = format_ident!("__field_{}", index);
          match field_stmt(quote!(#binding), field, type_param_li)? {
            Some(stmt) => {
              stmt_li.push(stmt);
              field_pat_li.push(quote!(#field_ident: #binding));
            }
            None => field_pat_li.push(quote!(#field_ident: _)),
          }
        }
        quote!(Self::#variant_ident { #(#field_pat_li),* })
      }
      Fields::Unnamed(unnamed) => {
        let mut field_pat_li = Vec::new();
        for (index, field) in unnamed.unnamed.iter().enumerate() {
          let binding = format_ident!("__field_{}", index);
          match field_stmt(quote!(#binding), field, type_param_li)? {
            Some(stmt) => {
              stmt_li.push(stmt);
              field_pat_li.push(quote!(#binding));
            }
            None => field_pat_li.push(quote!(_)),
          }
        }
        quote!(Self::#variant_ident(#(#field_pat_li),*))
      }
    };
    arm_li.push(quote!(#pattern => { #(#stmt_li)* }));
  }
  Ok(quote!(match self { #(#arm_li),* }))
}
