//! Compile-fail diagnostics for the rejs macros.

use trybuild::TestCases;

#[test]
fn ui() {
  let case = TestCases::new();
  case.compile_fail("tests/ui/*.rs");
}
