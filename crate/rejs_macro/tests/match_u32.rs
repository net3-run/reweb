//! Equivalence tests for the `match_u32` function-like macro.

use rejs_macro::match_u32;

fn classify(cp: u32) -> u8 {
  match_u32!(match cp {
    'a'..='z' => 1,
    'A'..='Z' => 2,
    '0'..='9' => 3,
    '\n' | '\r' | '\t' => 4,
    '\u{2028}' | '\u{2029}' => 5,
    '+' | '-' => 6,
    _ => 0,
  })
}

fn reference(cp: u32) -> u8 {
  match cp {
    0x61..=0x7A => 1,
    0x41..=0x5A => 2,
    0x30..=0x39 => 3,
    0x0A | 0x0D | 0x09 => 4,
    0x2028 | 0x2029 => 5,
    0x2B | 0x2D => 6,
    _ => 0,
  }
}

fn is_plus(code: u64) -> u8 {
  match_u32!(match code {
    '+' => 1,
    _ => 0,
  })
}

fn is_x(code: u32) -> u8 {
  match_u32!(match code {
    b'x' => 1,
    _ => 0,
  })
}

#[test]
fn matches_reference_across_code_point_range() {
  for cp in 0..=0x3000_u32 {
    assert_eq!(classify(cp), reference(cp), "code point U+{cp:04X}");
  }
}

#[test]
fn infers_comparison_width_from_scrutinee() {
  assert_eq!(is_plus(0x2B), 1);
  assert_eq!(is_plus(0x2C), 0);
  assert_eq!(is_plus(0x2B_u64), 1);
  assert_eq!(is_plus(0x2C_u64), 0);
  assert_eq!(is_plus(u64::from(u32::MAX)), 0);
}

#[test]
fn rewrites_byte_literal() {
  assert_eq!(is_x(u32::from(b'x')), 1);
  assert_eq!(is_x(u32::from(b'y')), 0);
}

/// A char literal in the guard or the arm body is not a pattern, so it must
/// keep its `char` type; both positions would stop compiling if rewritten.
fn guard_and_body_keep_char(code: u32, last: char) -> char {
  match_u32!(match code {
    '+' if last == 'x' => 'x',
    _ => 'y',
  })
}

#[test]
fn guard_and_arm_body_keep_char_literal() {
  assert_eq!(guard_and_body_keep_char(u32::from(b'+'), 'x'), 'x');
  assert_eq!(guard_and_body_keep_char(u32::from(b'+'), 'y'), 'y');
  assert_eq!(guard_and_body_keep_char(u32::from(b'-'), 'x'), 'y');
}

#[test]
fn nested_expansion_keeps_working() {
  fn pair(first: u32, second: u32) -> u8 {
    match_u32!(match first {
      '+' => match_u32!(match second {
        '+' => 2,
        '=' => 1,
        _ => 0,
      }),
      _ => 0,
    })
  }
  assert_eq!(pair(u32::from(b'+'), u32::from(b'+')), 2);
  assert_eq!(pair(u32::from(b'+'), u32::from(b'=')), 1);
  assert_eq!(pair(u32::from(b'+'), u32::from(b'-')), 0);
  assert_eq!(pair(u32::from(b'-'), u32::from(b'+')), 0);
}
