//! Unicode default case conversion and regular-expression case folding.

use crate::{
  prop::{BinaryProperty, has_binary_property},
  table::{
    self, CASE_DATA, FOLD_DATA, FOLD_LEN, FOLD_OFF, MAX_CODE_POINT, UCANON_DATA, UCANON_LEN,
    UCANON_OFF,
  },
};

const ASCII_CASE_BIT: u32 = 0x20;

/// Full lowercase mapping. Returns the number of code points written to `out`.
#[inline(always)]
pub fn to_lower(cp: u32, out: &mut [u32; 3]) -> usize {
  if cp < 0x80 {
    out[0] = if cp.wrapping_sub(0x41) < 26 {
      cp + ASCII_CASE_BIT
    } else {
      cp
    };
    return 1;
  }
  if cp > MAX_CODE_POINT {
    out[0] = cp;
    return 1;
  }
  let record = table::case_record(cp) as usize;
  if record == 0 {
    out[0] = cp;
    return 1;
  }
  let length = table::read_u32(CASE_DATA, record) as usize;
  if length == 0 {
    out[0] = cp;
    return 1;
  }
  debug_assert!(length <= out.len());
  for (index, slot) in out.iter_mut().take(length).enumerate() {
    *slot = table::read_u32(CASE_DATA, record + 2 + index);
  }
  length
}

/// Full uppercase mapping. Returns the number of code points written to `out`.
#[inline(always)]
pub fn to_upper(cp: u32, out: &mut [u32; 3]) -> usize {
  if cp < 0x80 {
    out[0] = if cp.wrapping_sub(0x61) < 26 {
      cp - ASCII_CASE_BIT
    } else {
      cp
    };
    return 1;
  }
  if cp > MAX_CODE_POINT {
    out[0] = cp;
    return 1;
  }
  let record = table::case_record(cp) as usize;
  if record == 0 {
    out[0] = cp;
    return 1;
  }
  let lower_length = table::read_u32(CASE_DATA, record) as usize;
  let length = table::read_u32(CASE_DATA, record + 1) as usize;
  if length == 0 {
    out[0] = cp;
    return 1;
  }
  debug_assert!(length <= out.len());
  let start = record + 2 + lower_length;
  for (index, slot) in out.iter_mut().take(length).enumerate() {
    *slot = table::read_u32(CASE_DATA, start + index);
  }
  length
}

/// Whether the code point has the Unicode `Cased` property.
#[inline(always)]
pub fn is_cased(cp: u32) -> bool {
  if cp < 0x80 {
    return cp.wrapping_sub(0x41) < 26 || cp.wrapping_sub(0x61) < 26;
  }
  cp <= MAX_CODE_POINT && has_binary_property(cp, BinaryProperty::Cased)
}

/// Whether the code point has the Unicode `Case_Ignorable` property.
#[inline(always)]
pub fn is_case_ignorable(cp: u32) -> bool {
  cp <= MAX_CODE_POINT && has_binary_property(cp, BinaryProperty::CaseIgnorable)
}

/// Whether the sigma at `index` satisfies the Unicode `Final_Sigma` context.
///
/// The caller supplies the complete code point sequence. Case-ignorable
/// characters between the sigma and its neighbours are skipped, as required by
/// Unicode Default Case Conversion.
pub fn is_final_sigma(input: &[u32], index: usize) -> bool {
  if index >= input.len() {
    return false;
  }
  let mut before_cased = false;
  for &cp in input[..index].iter().rev() {
    if is_case_ignorable(cp) {
      continue;
    }
    before_cased = is_cased(cp);
    break;
  }
  if !before_cased {
    return false;
  }
  for &cp in &input[index + 1..] {
    if is_case_ignorable(cp) {
      continue;
    }
    if is_cased(cp) {
      return false;
    }
    break;
  }
  true
}

#[inline(always)]
fn class_key(offset_data: &[u8], value_data: &[u8], class: u16) -> u32 {
  let offset = table::read_u32(offset_data, class as usize - 1) as usize;
  table::read_u32(value_data, offset)
}

/// ECMAScript `Canonicalize` for regular-expression matching.
///
/// In Unicode mode this is Unicode simple case folding.  In legacy mode it is
/// the single-code-point uppercase mapping, except that a non-ASCII character
/// whose uppercase is ASCII maps to itself and a multi-code-point uppercase
/// maps to itself.
#[inline(always)]
pub fn canonicalize_regex(cp: u32, unicode_mode: bool) -> u32 {
  if unicode_mode {
    if cp < 0x80 {
      return if cp.wrapping_sub(0x41) < 26 {
        cp + ASCII_CASE_BIT
      } else {
        cp
      };
    }
    if cp > MAX_CODE_POINT {
      return cp;
    }
    let class = table::fold_class(cp);
    if class == 0 {
      cp
    } else {
      class_key(FOLD_OFF, FOLD_DATA, class)
    }
  } else {
    if cp < 0x80 {
      return if cp.wrapping_sub(0x61) < 26 {
        cp - ASCII_CASE_BIT
      } else {
        cp
      };
    }
    if cp > 0xFFFF {
      return cp;
    }
    let class = table::ucanon_class(cp);
    if class == 0 {
      cp
    } else {
      class_key(UCANON_OFF, UCANON_DATA, class)
    }
  }
}

#[inline(always)]
fn write_single(cp: u32, out: &mut [u32; 4]) -> usize {
  out[0] = cp;
  1
}

/// Fill `out` with every code point equivalent to `cp` under ignore-case.
///
/// Unicode mode uses the simple case folding class (for example `k`, `K` and
/// U+212A share one class).  Legacy mode compares UTF-16 code units, so it only
/// considers code points below U+10000 and splits classes whose uppercase
/// mapping differs.
pub fn case_fold_equiv(cp: u32, unicode_mode: bool, out: &mut [u32; 4]) -> usize {
  let (class, offset_data, length_data, value_data) = if unicode_mode {
    if cp > MAX_CODE_POINT {
      return write_single(cp, out);
    }
    (table::fold_class(cp), FOLD_OFF, FOLD_LEN, FOLD_DATA)
  } else {
    if cp > 0xFFFF {
      return write_single(cp, out);
    }
    (table::ucanon_class(cp), UCANON_OFF, UCANON_LEN, UCANON_DATA)
  };
  if class == 0 {
    return write_single(cp, out);
  }
  let index = class as usize - 1;
  let offset = table::read_u32(offset_data, index) as usize;
  let length = table::read_u8(length_data, index) as usize;
  debug_assert!(length <= out.len());
  for (slot_index, slot) in out.iter_mut().take(length).enumerate() {
    *slot = table::read_u32(value_data, offset + 1 + slot_index);
  }
  length
}
