//! `match_u32!`: turn character patterns into integer patterns.
//!
//! A character literal in pattern position has type `char`, so it cannot be
//! matched directly against a `u32` code point or a packed `u64`. The macro
//! rewrites every character, byte and escape literal inside the patterns of a
//! match expression into an unsuffixed integer literal. Type inference then
//! picks the width of the scrutinee, letting the compiler emit one integer
//! comparison (or a jump table) per branch.
//!
//! Only patterns are rewritten. Guard expressions and arm bodies keep their
//! original tokens, because a `char` literal there may legitimately be
//! converted at runtime. Range endpoints that are not literals are left
//! untouched, so their types must already match the scrutinee.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{
  Expr, ExprLit, ExprMatch, Lit, LitInt, Pat, Result,
  visit_mut::{self, VisitMut},
};

pub(crate) fn expand(input: TokenStream) -> Result<TokenStream> {
  let mut expr: ExprMatch = syn::parse2(input)?;
  let mut rewriter = CharRewriter;
  for arm in &mut expr.arms {
    rewriter.visit_pat_mut(&mut arm.pat);
  }
  Ok(quote!(#expr))
}

/// Visitor that rewrites character patterns into integer patterns.
struct CharRewriter;

impl CharRewriter {
  /// Rewrite a character or byte literal into its unsuffixed code point.
  fn rewrite_lit(lit: &mut Lit) {
    let code = match lit {
      Lit::Char(value) => value.value() as u32,
      Lit::Byte(value) => value.value() as u32,
      _ => return,
    };
    *lit = Lit::Int(LitInt::new(&code.to_string(), lit.span()));
  }

  fn rewrite_endpoint(expr: &mut Expr) {
    if let Expr::Lit(ExprLit { lit, .. }) = expr {
      Self::rewrite_lit(lit);
    }
  }
}

impl VisitMut for CharRewriter {
  fn visit_pat_mut(&mut self, pat: &mut Pat) {
    match pat {
      Pat::Lit(pat_lit) => {
        Self::rewrite_lit(&mut pat_lit.lit);
      }
      Pat::Range(range) => {
        if let Some(start) = range.start.as_deref_mut() {
          Self::rewrite_endpoint(start);
        }
        if let Some(end) = range.end.as_deref_mut() {
          Self::rewrite_endpoint(end);
        }
      }
      _ => {}
    }
    // Recurse into or-patterns, tuple/struct patterns and nested ranges.
    visit_mut::visit_pat_mut(self, pat);
  }
}

#[cfg(test)]
mod test {
  use quote::quote;

  use super::expand;

  #[test]
  fn rewrites_char_or_and_range_pattern() {
    let output = expand(quote! {
      match code {
        'a' | 'b'..='c' => 1,
        _ => 0,
      }
    })
    .expect("expansion succeeds");
    let text = output.to_string();
    assert!(!text.contains("'a'"), "char literal survived: {text}");
    assert!(text.contains("97"), "missing 'a' code point: {text}");
    assert!(text.contains("98"), "missing 'b' code point: {text}");
    assert!(text.contains("99"), "missing 'c' code point: {text}");
  }
}
