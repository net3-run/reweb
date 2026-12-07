//! Core primitives shared by every rejs subsystem.
//!
//! This crate is the bottom of the dependency graph. It defines the 64-bit
//! NaN-boxed [`Value`], interned [`AtomId`]s, source [`Span`]s and the unified
//! [`CoreError`]. Heap references are carried as 48-bit raw addresses so this
//! crate stays free of any dependency on the garbage collector or the object
//! model.

mod atom;
mod error;
pub mod predefined;
mod span;
mod value;

use core::mem::{align_of, size_of};

pub use atom::{AtomId, AtomKind, AtomStr, AtomTable, MAX_ARRAY_INDEX, MAX_INLINE_INDEX};
pub use error::{CoreError, JsErrorKind, Result};
pub use span::{SourceLoc, Span};
pub use value::{CANONICAL_NAN, HeapTag, Value};

const _: () = assert!(size_of::<Value>() == 8);
const _: () = assert!(align_of::<Value>() == 8);
