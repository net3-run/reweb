//! Compile-time Unicode tables for the rejs JavaScript engine.
//!
//! The crate embeds deduplicated two-level page tables generated from the
//! Unicode Character Database and has no external dependencies.  Code-point
//! property lookups are O(1); string-property sequence lists are scanned per
//! entry.  ASCII predicates use an inline fast path.
//!
//! # Trust boundary
//!
//! Every file under `ucd/` and the generated name tables come from
//! `gen/unicode_gen.py`, which verifies the SHA-256 of all Unicode 17.0.0
//! inputs recorded in `gen/README.md`; a changed or missing input aborts
//! generation.  Outer table sizes are fixed by `const` assertions, and the
//! generator cross-checks the binary-property enum against its generated
//! count, so an incompatible size or property layout is rejected at compile
//! time or generation time.  Indices stored inside a table are trusted
//! generator output: lookups do not bounds-check them at runtime, and
//! hand-edited tables are outside the supported contract.

#![forbid(unsafe_code)]

mod case;
mod error;
mod norm;
mod prop;
mod prop_name;
mod script_name;
mod table;

pub use case::{
  canonicalize_regex, case_fold_equiv, is_case_ignorable, is_cased, is_final_sigma, to_lower,
  to_upper,
};
pub use error::{Error, Result};
pub use norm::{NormalForm, canonical_combining_class, normalize};
pub use prop::{
  BinaryProperty, GeneralCategory, Script, ScriptSet, Sequence, StringProperty, StringPropertyKind,
  general_category, has_binary_property, is_general_category, is_id_continue, is_id_start,
  is_line_terminator, is_whitespace, script, script_extension, string_property,
};
pub use prop_name::{binary_property_by_name, general_category_by_name, string_property_by_name};
pub use script_name::script_by_name;
pub use table::MAX_CODE_POINT;
