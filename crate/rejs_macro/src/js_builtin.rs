//! `#[js_builtin]`: turn hook functions into a static descriptor table.
//!
//! The macro consumes an inline module. Every function marked with
//! `#[js(name = "...", length = N, kind = ...)]` becomes a `BuiltinDesc`
//! constant, and all entries are collected into one `const` table.
//! Unmarked functions stay untouched and can act as local helpers. Every JS
//! name in one table must be unique, getter and setter pairs included.
//!
//! Everything is evaluated at compile time: the resulting table is a plain
//! slice of `Copy` descriptors, so the runtime performs no allocation and no
//! dynamic dispatch. All marked hooks in one block must share one signature.
//! A module may contain only function items and `use` declarations.

use proc_macro2::{Literal, Span, TokenStream};
use quote::{format_ident, quote};
use syn::{
  Attribute, Error, Expr, FnArg, GenericArgument, Ident, Item, ItemFn, ItemMod, LitInt, LitStr,
  Meta, PathArguments, Result, ReturnType, Safety, Token, Type, parse::Parser, parse_quote,
  punctuated::Punctuated,
};

/// Default name of the generated descriptor table.
fn default_table() -> Ident {
  Ident::new("BUILTIN_LI", Span::call_site())
}

/// Hook kind, mirroring the generated `BuiltinKind` enum.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
  Function,
  Method,
  Getter,
  Setter,
  Constructor,
}

impl Kind {
  /// Canonical emission order, independent of source order.
  const ORDER_LI: [Kind; 5] = [
    Kind::Function,
    Kind::Method,
    Kind::Getter,
    Kind::Setter,
    Kind::Constructor,
  ];

  fn parse(ident: &Ident) -> Result<Self> {
    let path = ident.to_string();
    match path.as_str() {
      "function" => Ok(Self::Function),
      "method" => Ok(Self::Method),
      "getter" => Ok(Self::Getter),
      "setter" => Ok(Self::Setter),
      "constructor" => Ok(Self::Constructor),
      _ => Err(Error::new_spanned(
        ident,
        "unknown builtin kind; expected function, method, getter, setter or constructor",
      )),
    }
  }

  fn variant(self) -> Ident {
    let name = match self {
      Self::Function => "Function",
      Self::Method => "Method",
      Self::Getter => "Getter",
      Self::Setter => "Setter",
      Self::Constructor => "Constructor",
    };
    Ident::new(name, Span::call_site())
  }
}

/// Parsed `#[js(..)]` attributes of one hook.
#[derive(Default)]
struct Mark {
  name: Option<LitStr>,
  length: Option<u32>,
  kind: Option<Kind>,
}

/// One table entry.
struct Entry {
  name: LitStr,
  length: u32,
  kind: Kind,
  func: Ident,
  desc: Ident,
}

/// Uniform hook signature shared by a block.
struct SigShape {
  arg_ty_li: Vec<Type>,
  ret_ty: Type,
}

pub(crate) fn expand(attr: TokenStream, item: TokenStream) -> Result<TokenStream> {
  let table_ident = parse_table(attr)?;
  let mut module: ItemMod = syn::parse2(item)?;
  let Some((_, item_li)) = module.content.as_mut() else {
    return Err(Error::new_spanned(
      &module.ident,
      "js_builtin requires an inline module, not a file module",
    ));
  };

  let mut entry_li = Vec::new();
  let mut shape: Option<SigShape> = None;
  for item in item_li.iter_mut() {
    // Only hook functions carry descriptors; imports are needed to name the
    // shared signature, and any other item would sit outside the table.
    let Item::Fn(func) = item else {
      if matches!(item, Item::Use(_)) {
        continue;
      }
      return Err(Error::new_spanned(
        item,
        "js_builtin modules may only contain hook functions and use declarations",
      ));
    };
    let Some(mark) = parse_mark(&func.attrs)? else {
      continue;
    };
    reject_cfg(&func.attrs)?;
    let func_shape = signature_of(func)?;
    if shape.is_none() {
      shape = Some(func_shape);
    }
    let func_ident = func.sig.ident.clone();
    entry_li.push(Entry {
      name: match mark.name {
        Some(name) => name,
        None => LitStr::new(&unraw(&func_ident), func_ident.span()),
      },
      length: mark.length.unwrap_or(0),
      kind: mark.kind.unwrap_or(Kind::Function),
      desc: desc_ident(&func_ident),
      func: func_ident,
    });
    func.attrs.retain(|attr| !attr.path().is_ident("js"));
  }

  let Some(shape) = shape else {
    return Err(Error::new_spanned(
      &module.ident,
      "js_builtin requires at least one function marked with #[js(..)]",
    ));
  };

  for (index, entry) in entry_li.iter().enumerate() {
    if entry_li[..index]
      .iter()
      .any(|previous| previous.name.value() == entry.name.value())
    {
      return Err(Error::new_spanned(
        &entry.func,
        format!(
          "duplicate JS name `{}` in one builtin table; names must be unique",
          entry.name.value()
        ),
      ));
    }
    if entry_li[..index]
      .iter()
      .any(|previous| previous.desc == entry.desc)
    {
      return Err(Error::new_spanned(
        &entry.func,
        format!(
          "descriptor `{}` is generated twice; rename one of the hooks",
          entry.desc
        ),
      ));
    }
  }

  let arg_ty_li = &shape.arg_ty_li;
  let ret_ty = &shape.ret_ty;
  // Storing every hook into this pointer type lets the compiler accept
  // equivalent spellings such as a type alias, while a genuine mismatch is
  // reported at the offending function.
  let fn_ty: Type = parse_quote!(fn(#(#arg_ty_li),*) -> #ret_ty);

  let kind_variant_li: Vec<Ident> = Kind::ORDER_LI
    .iter()
    .filter(|kind| entry_li.iter().any(|entry| entry.kind == **kind))
    .map(|kind| kind.variant())
    .collect();

  let desc_li = entry_li.iter().map(|entry| {
    let name = &entry.name;
    let length = Literal::u32_unsuffixed(entry.length);
    let kind = entry.kind.variant();
    let func = &entry.func;
    let desc = &entry.desc;
    let doc = format!("Static descriptor for the `{}` builtin.", name.value());
    quote! {
      #[doc = #doc]
      pub const #desc: BuiltinDesc = BuiltinDesc {
        name: #name,
        length: #length,
        kind: BuiltinKind::#kind,
        func: #func,
      };
    }
  });

  let desc_ident_li = entry_li.iter().map(|entry| &entry.desc);
  let generated = quote! {
    /// Kind of a builtin hook.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum BuiltinKind {
      #(#kind_variant_li),*
    }

    /// Static descriptor of one builtin hook.
    #[derive(Clone, Copy, Debug)]
    pub struct BuiltinDesc {
      /// JavaScript property name.
      pub name: &'static str,
      /// Declared `length` property.
      pub length: u32,
      /// Hook kind.
      pub kind: BuiltinKind,
      /// Hook function pointer.
      pub func: #fn_ty,
    }

    #(#desc_li)*

    /// Static table of builtin descriptors.
    pub const #table_ident: &[BuiltinDesc] = &[#(#desc_ident_li),*];
  };

  let generated: syn::File = syn::parse2(generated)?;
  item_li.extend(generated.items);
  Ok(quote!(#module))
}

fn parse_table(attr: TokenStream) -> Result<Ident> {
  let mut table = default_table();
  if attr.is_empty() {
    return Ok(table);
  }
  let meta_li = Punctuated::<Meta, Token![,]>::parse_terminated.parse2(attr)?;
  for meta in meta_li {
    if meta.path().is_ident("table") {
      let Meta::NameValue(value) = &meta else {
        return Err(Error::new_spanned(&meta, "expected `table = IDENT`"));
      };
      let Expr::Path(path) = &value.value else {
        return Err(Error::new_spanned(
          &value.value,
          "table must be an identifier",
        ));
      };
      table = path
        .path
        .get_ident()
        .cloned()
        .ok_or_else(|| Error::new_spanned(path, "table must be an identifier"))?;
    } else {
      return Err(Error::new_spanned(
        meta,
        "unsupported js_builtin option; expected `table`",
      ));
    }
  }
  Ok(table)
}

fn parse_mark(attr_li: &[Attribute]) -> Result<Option<Mark>> {
  let mut mark: Option<Mark> = None;
  for attr in attr_li {
    if !attr.path().is_ident("js") {
      continue;
    }
    let mark = mark.get_or_insert_with(Mark::default);
    attr.parse_nested_meta(|meta| {
      if meta.path.is_ident("name") {
        mark.name = Some(meta.value()?.parse()?);
        Ok(())
      } else if meta.path.is_ident("length") {
        let length: LitInt = meta.value()?.parse()?;
        mark.length = Some(length.base10_parse()?);
        Ok(())
      } else if meta.path.is_ident("kind") {
        let ident: Ident = meta.value()?.parse()?;
        mark.kind = Some(Kind::parse(&ident)?);
        Ok(())
      } else {
        Err(meta.error("unsupported js option; expected name, length or kind"))
      }
    })?;
  }
  Ok(mark)
}

/// `#[cfg]` would make table entries conditional, which a const array cannot
/// express; require the caller to gate the whole module instead.
fn reject_cfg(attr_li: &[Attribute]) -> Result<()> {
  for attr in attr_li {
    if attr.path().is_ident("cfg") || attr.path().is_ident("cfg_attr") {
      return Err(Error::new_spanned(
        attr,
        "cfg attributes are not supported on builtin hooks; gate the whole js_builtin module",
      ));
    }
  }
  Ok(())
}

fn signature_of(func: &ItemFn) -> Result<SigShape> {
  let sig = &func.sig;
  if !sig.generics.params.is_empty() || sig.generics.where_clause.is_some() {
    return Err(Error::new_spanned(
      &sig.ident,
      "builtin hooks cannot be generic because they are stored as plain function pointers",
    ));
  }
  if sig.asyncness.is_some() || sig.constness.is_some() || matches!(sig.safety, Safety::Unsafe(_)) {
    return Err(Error::new_spanned(
      &sig.ident,
      "builtin hooks must be plain safe synchronous functions",
    ));
  }
  if sig.abi.is_some() || sig.variadic.is_some() {
    return Err(Error::new_spanned(
      &sig.ident,
      "builtin hooks cannot use an ABI or variadic arguments",
    ));
  }
  let mut arg_ty_li = Vec::new();
  for input in &sig.inputs {
    match input {
      FnArg::Receiver(receiver) => {
        return Err(Error::new_spanned(
          receiver,
          "builtin hooks must be free functions, not methods",
        ));
      }
      FnArg::Typed(typed) => arg_ty_li.push((*typed.ty).clone()),
    }
  }
  let ret_ty = match &sig.output {
    ReturnType::Default => parse_quote!(()),
    ReturnType::Type(_, ty) => (**ty).clone(),
  };
  // A function pointer type cannot elide the output lifetime when several
  // inputs are borrowed, so require an owned return value.
  if has_elided_reference(&ret_ty) {
    return Err(Error::new_spanned(
      &sig.ident,
      "builtin hooks must return an owned type; a borrowed return needs an explicit lifetime",
    ));
  }
  Ok(SigShape { arg_ty_li, ret_ty })
}

fn has_elided_reference(ty: &Type) -> bool {
  match ty {
    Type::Reference(reference) => {
      reference.lifetime.is_none() || has_elided_reference(&reference.elem)
    }
    Type::Path(path) => path
      .path
      .segments
      .iter()
      .any(|segment| match &segment.arguments {
        PathArguments::AngleBracketed(angle) => angle.args.iter().any(|arg| match arg {
          GenericArgument::Type(inner) => has_elided_reference(inner),
          _ => false,
        }),
        _ => false,
      }),
    Type::Array(array) => has_elided_reference(&array.elem),
    Type::Slice(slice) => has_elided_reference(&slice.elem),
    Type::Paren(paren) => has_elided_reference(&paren.elem),
    Type::Group(group) => has_elided_reference(&group.elem),
    Type::Tuple(tuple) => tuple.elems.iter().any(has_elided_reference),
    _ => false,
  }
}

/// Identifier text without the raw-identifier prefix.
fn unraw(ident: &Ident) -> String {
  let name = ident.to_string();
  name.strip_prefix("r#").unwrap_or(&name).to_owned()
}

fn desc_ident(func: &Ident) -> Ident {
  format_ident!("{}_DESC", unraw(func).to_uppercase(), span = func.span())
}
