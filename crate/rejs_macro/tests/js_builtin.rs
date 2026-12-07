//! Descriptor table tests for the `js_builtin` attribute macro.

use rejs_macro::js_builtin;

type Val = i64;

#[js_builtin]
pub mod array {
  use super::Val;

  #[js(name = "push", length = 1, kind = method)]
  pub fn push(this: Val, arg_li: &[Val]) -> Val {
    this + arg_li.len() as Val
  }

  #[js(name = "length", kind = getter)]
  pub fn length(this: Val, _arg_li: &[Val]) -> Val {
    this + 1
  }

  #[js(length = 2)]
  pub fn join(this: Val, arg_li: &[Val]) -> Val {
    this * arg_li.len() as Val
  }

  /// Unmarked helpers stay in the module and are not part of the table.
  pub fn helper(value: Val) -> Val {
    value + 100
  }
}

#[js_builtin(table = MATH_BUILTIN_LI)]
pub mod math {
  use super::Val;

  #[js(name = "abs", kind = function)]
  pub fn abs(this: Val, _arg_li: &[Val]) -> Val {
    if this < 0 { -this } else { this }
  }
}

#[js_builtin(table = ALIAS_BUILTIN_LI)]
pub mod alias {
  use super::Val;

  #[js(name = "alias")]
  pub fn alias(this: Val, _arg_li: &[Val]) -> Val {
    this
  }

  #[js(name = "plain")]
  pub fn plain(this: i64, _arg_li: &[i64]) -> i64 {
    this + 1
  }
}

const ARRAY_LEN: usize = array::BUILTIN_LI.len();
const ARRAY_FIRST_NAME: &str = array::BUILTIN_LI[0].name;
const ARRAY_LAST_LENGTH: u32 = array::BUILTIN_LI[2].length;
const ARRAY_PUSH: fn(Val, &[Val]) -> Val = array::BUILTIN_LI[0].func;

#[test]
fn table_is_usable_in_const_context() {
  assert_eq!(ARRAY_LEN, 3);
  assert_eq!(ARRAY_FIRST_NAME, "push");
  assert_eq!(ARRAY_LAST_LENGTH, 2);
  assert_eq!(ARRAY_PUSH(1, &[2, 3]), 3);
}

#[test]
fn table_preserves_order_and_metadata() {
  assert_eq!(array::BUILTIN_LI.len(), 3);

  let push = &array::BUILTIN_LI[0];
  assert_eq!(push.name, "push");
  assert_eq!(push.length, 1);
  assert_eq!(push.kind, array::BuiltinKind::Method);
  assert_eq!((push.func)(10, &[1, 2, 3]), 13);

  let length = &array::BUILTIN_LI[1];
  assert_eq!(length.name, "length");
  assert_eq!(length.length, 0);
  assert_eq!(length.kind, array::BuiltinKind::Getter);
  assert_eq!((length.func)(1, &[]), 2);

  let join = &array::BUILTIN_LI[2];
  assert_eq!(join.name, "join");
  assert_eq!(join.length, 2);
  assert_eq!(join.kind, array::BuiltinKind::Function);
  assert_eq!((join.func)(3, &[1, 1]), 6);

  assert_eq!(array::PUSH_DESC.name, "push");
  assert_eq!(array::LENGTH_DESC.name, "length");
  assert_eq!(array::JOIN_DESC.name, "join");
  assert_eq!(array::PUSH_DESC.length, 1);
  assert_eq!(array::helper(1), 101);
}

#[test]
fn custom_table_name_and_single_kind_block() {
  assert_eq!(math::MATH_BUILTIN_LI.len(), 1);
  let abs = &math::MATH_BUILTIN_LI[0];
  assert_eq!(abs.name, "abs");
  assert_eq!(abs.length, 0);
  assert_eq!(abs.kind, math::BuiltinKind::Function);
  assert_eq!((abs.func)(-5, &[]), 5);
  assert_eq!(math::ABS_DESC.name, "abs");
}

#[test]
fn alias_and_plain_spelling_share_one_signature() {
  assert_eq!(alias::ALIAS_BUILTIN_LI.len(), 2);
  assert_eq!((alias::ALIAS_BUILTIN_LI[0].func)(7, &[]), 7);
  assert_eq!((alias::ALIAS_BUILTIN_LI[1].func)(7, &[]), 8);
  assert_eq!(alias::ALIAS_DESC.name, "alias");
  assert_eq!(alias::PLAIN_DESC.name, "plain");
}
