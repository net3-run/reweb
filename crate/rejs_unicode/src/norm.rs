//! Unicode normalization forms NFC, NFD, NFKC and NFKD.

use crate::table::{self, COMPOSE_DATA, MAX_CODE_POINT, NFD_DATA, NFKD_DATA};

/// A Unicode normalization form.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NormalForm {
  /// Canonical composition.
  Nfc,
  /// Canonical decomposition.
  Nfd,
  /// Compatibility composition.
  Nfkc,
  /// Compatibility decomposition.
  Nfkd,
}

const S_BASE: u32 = 0xAC00;
const L_BASE: u32 = 0x1100;
const V_BASE: u32 = 0x1161;
const T_BASE: u32 = 0x11A7;
const L_COUNT: u32 = 19;
const V_COUNT: u32 = 21;
const T_COUNT: u32 = 28;
const N_COUNT: u32 = V_COUNT * T_COUNT;
const S_COUNT: u32 = L_COUNT * N_COUNT;

/// Canonical combining class of a code point.
#[inline]
pub fn canonical_combining_class(cp: u32) -> u8 {
  if cp > MAX_CODE_POINT {
    0
  } else {
    table::ccc(cp)
  }
}

/// Normalize `input` into `output`, replacing the previous contents.
pub fn normalize(form: NormalForm, input: &[u32], output: &mut Vec<u32>) {
  let compatible = matches!(form, NormalForm::Nfkc | NormalForm::Nfkd);
  let compose = matches!(form, NormalForm::Nfc | NormalForm::Nfkc);
  let mut decomposed = Vec::with_capacity(input.len());
  for &cp in input {
    append_decomposition(cp, compatible, &mut decomposed);
  }
  canonical_order(&mut decomposed);
  output.clear();
  output.reserve(decomposed.len());
  if compose {
    compose_into(&decomposed, output);
  } else {
    output.extend_from_slice(&decomposed);
  }
}

fn append_decomposition(cp: u32, compatible: bool, output: &mut Vec<u32>) {
  let syllable_index = cp.wrapping_sub(S_BASE);
  if syllable_index < S_COUNT {
    output.push(L_BASE + syllable_index / N_COUNT);
    output.push(V_BASE + (syllable_index % N_COUNT) / T_COUNT);
    let tail_index = syllable_index % T_COUNT;
    if tail_index != 0 {
      output.push(T_BASE + tail_index);
    }
    return;
  }
  if cp > MAX_CODE_POINT {
    output.push(cp);
    return;
  }
  let record = if compatible {
    table::nfkd_record(cp)
  } else {
    table::nfd_record(cp)
  } as usize;
  if record == 0 {
    output.push(cp);
    return;
  }
  let data = if compatible { NFKD_DATA } else { NFD_DATA };
  let length = table::read_u32(data, record) as usize;
  for index in 0..length {
    output.push(table::read_u32(data, record + 1 + index));
  }
}

fn canonical_order(output: &mut [u32]) {
  let mut index = 1;
  while index < output.len() {
    let combining_class = canonical_combining_class(output[index]);
    if combining_class != 0 {
      let mut position = index;
      while position > 0 {
        let previous = canonical_combining_class(output[position - 1]);
        if previous <= combining_class {
          break;
        }
        output.swap(position - 1, position);
        position -= 1;
      }
    }
    index += 1;
  }
}

fn compose_into(decomposed: &[u32], output: &mut Vec<u32>) {
  let mut starter_position = None;
  let mut starter = 0;
  let mut last_class = 0;
  for &cp in decomposed {
    let combining_class = canonical_combining_class(cp);
    if let Some(position) = starter_position
      && (last_class < combining_class || last_class == 0)
      && let Some(composite) = compose_pair(starter, cp)
    {
      output[position] = composite;
      starter = composite;
      continue;
    }
    if combining_class == 0 {
      starter_position = Some(output.len());
      starter = cp;
    }
    last_class = combining_class;
    output.push(cp);
  }
}

fn compose_pair(first: u32, second: u32) -> Option<u32> {
  let lead_index = first.wrapping_sub(L_BASE);
  if lead_index < L_COUNT {
    let vowel_index = second.wrapping_sub(V_BASE);
    if vowel_index < V_COUNT {
      return Some(S_BASE + (lead_index * V_COUNT + vowel_index) * T_COUNT);
    }
  }
  let syllable_index = first.wrapping_sub(S_BASE);
  if syllable_index < S_COUNT && syllable_index.is_multiple_of(T_COUNT) {
    let tail_index = second.wrapping_sub(T_BASE);
    if tail_index > 0 && tail_index < T_COUNT {
      return Some(first + tail_index);
    }
  }
  if first > MAX_CODE_POINT {
    return None;
  }
  let record = table::compose_record(first) as usize;
  if record == 0 {
    return None;
  }
  let count = table::read_u32(COMPOSE_DATA, record) as usize;
  for index in 0..count {
    let position = record + 1 + index * 2;
    if table::read_u32(COMPOSE_DATA, position) == second {
      return Some(table::read_u32(COMPOSE_DATA, position + 1));
    }
  }
  None
}
