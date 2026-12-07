//! Compile-time proc macros for the rejs engine.
//!
//! Every macro here expands to static, monomorphised code. No trait object,
//! heap allocation or runtime lookup is introduced, which keeps the engine's
//! hot paths free of dynamic dispatch:
//!
//! - [`GcTrace`](macro@GcTrace) derives a zero-vtable GC tracing method.
//! - [`js_object`](macro@js_object) validates `#[repr(C)]` objects and emits
//!   inline-slot offset constants.
//! - [`js_builtin`](macro@js_builtin) turns a block of hook functions into a
//!   static descriptor table.
//! - [`match_u32`](macro@match_u32) rewrites character patterns into integer
//!   patterns so the compiler emits single-instruction comparisons.

use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use syn::Result;

mod gc_trace;
mod js_builtin;
mod js_object;
mod match_u32;

/// Derive a static GC trace method for structures and enums.
///
/// Fields whose type is `GcPtr<..>` or `Value` are traced automatically;
/// arrays of those types are traced element by element. Use
/// `#[gc(trace)]` for any other field that implements the trace trait and
/// `#[gc(skip)]` to explicitly opt a field out. A field that embeds a GC
/// pointer in a wrapper (for example `Option<GcPtr<T>>`) must be annotated,
/// otherwise the derive reports an error instead of silently missing it.
/// Type aliases of a GC pointer are not visible to the macro, so they also
/// need `#[gc(trace)]`. A field whose type is a generic parameter is never
/// traced automatically and demands the same explicit choice.
///
/// By default the generated implementation refers to `::rejs_gc`; pass
/// `#[gc(crate = path)]` to point at another crate or module. Types that
/// declare `#[gc(allow_finalizer)]` skip the compile-time `needs_drop`
/// assertion that rejects implicit destructors on nursery-managed cells.
/// For generic types that assertion runs when the generated method is
/// monomorphised.
#[proc_macro_derive(GcTrace, attributes(gc))]
pub fn derive_gc_trace(input: TokenStream) -> TokenStream {
  emit(gc_trace::expand(input.into()))
}

/// Validate a `#[repr(C)]` object layout and generate inline-slot helpers.
///
/// The last field must be an array (normally `[Value; N]`). The macro checks
/// `#[repr(C)]`, rejects packed layouts and zero-sized slot elements, and
/// emits the inline slot start/end offsets, the slot count and zero-cost slice
/// accessors.
#[proc_macro_attribute]
pub fn js_object(attr: TokenStream, item: TokenStream) -> TokenStream {
  emit(js_object::expand(attr.into(), item.into()))
}

/// Expand a module of builtin hook functions into a static descriptor table.
///
/// Hook functions are marked with `#[js(name = "...", length = N, kind = ...)]`
/// where `kind` is one of `function`, `method`, `getter`, `setter` or
/// `constructor`. All marked functions must share one signature, and JS names
/// must be unique within one table, getter and setter pairs included.
#[proc_macro_attribute]
pub fn js_builtin(attr: TokenStream, item: TokenStream) -> TokenStream {
  emit(js_builtin::expand(attr.into(), item.into()))
}

/// Rewrite character, byte and escape literals in match patterns into integer
/// patterns.
///
/// The produced integer literals are unsuffixed, so a match on a `u32` code
/// point yields 32-bit comparisons while a match on a packed `u64` pair yields
/// 64-bit comparisons. Range patterns and or-patterns are rewritten as well;
/// non-literal range endpoints stay untouched.
#[proc_macro]
pub fn match_u32(input: TokenStream) -> TokenStream {
  emit(match_u32::expand(input.into()))
}

fn emit(result: Result<TokenStream2>) -> TokenStream {
  result.unwrap_or_else(|err| err.to_compile_error()).into()
}
