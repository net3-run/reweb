use rejs_unicode::{
  canonicalize_regex, case_fold_equiv, is_case_ignorable, is_cased, is_final_sigma, to_lower,
  to_upper,
};

fn lower(input: &[u32]) -> Vec<u32> {
  let mut result = Vec::with_capacity(input.len());
  let mut buffer = [0u32; 3];
  for (index, &cp) in input.iter().enumerate() {
    let length = to_lower(cp, &mut buffer);
    result.extend_from_slice(&buffer[..length]);
    if cp == 0x03A3
      && is_final_sigma(input, index)
      && let Some(last) = result.last_mut()
    {
      *last = 0x03C2;
    }
  }
  result
}

#[test]
fn greek_final_sigma_uses_context() {
  let odysseus = [
    0x039F, 0x0394, 0x03A5, 0x03A3, 0x03A3, 0x0395, 0x03A5, 0x03A3,
  ];
  assert_eq!(
    lower(&odysseus),
    [
      0x03BF, 0x03B4, 0x03C5, 0x03C3, 0x03C3, 0x03B5, 0x03C5, 0x03C2
    ]
  );
  assert!(is_final_sigma(&odysseus, 7));
  assert!(!is_final_sigma(&odysseus, 3));
  assert!(!is_final_sigma(&[], 0));

  let with_ignorable = [0x0391, 0x0027, 0x03A3];
  assert!(is_final_sigma(&with_ignorable, 2));
  assert_eq!(lower(&with_ignorable), [0x03B1, 0x0027, 0x03C2]);

  let before_cased = [0x0391, 0x03A3, 0x0027, 0x0392];
  assert!(!is_final_sigma(&before_cased, 1));
  assert_eq!(lower(&before_cased), [0x03B1, 0x03C3, 0x0027, 0x03B2]);

  let mut output = [0u32; 3];
  assert_eq!(to_lower(0x03A3, &mut output), 1);
  assert_eq!(output[0], 0x03C3);
}

#[test]
fn full_case_mapping_expands() {
  let mut output = [0u32; 3];
  assert_eq!(to_upper(0x00DF, &mut output), 2);
  assert_eq!(&output[..2], &[0x0053, 0x0053]);
  assert_eq!(to_lower(0x0130, &mut output), 2);
  assert_eq!(&output[..2], &[0x0069, 0x0307]);
  assert_eq!(to_upper(0xFB01, &mut output), 2);
  assert_eq!(&output[..2], &[0x0046, 0x0049]);
  assert_eq!(to_upper(0x0390, &mut output), 3);
  assert_eq!(&output[..3], &[0x0399, 0x0308, 0x0301]);
  assert_eq!(to_lower(0x41, &mut output), 1);
  assert_eq!(output[0], 0x61);
  assert_eq!(to_upper(0x61, &mut output), 1);
  assert_eq!(output[0], 0x41);
}

#[test]
fn cased_and_case_ignorable() {
  assert!(is_cased(0x41));
  assert!(is_cased(0x03A3));
  assert!(!is_cased(0x30));
  assert!(is_case_ignorable(0x0301));
  assert!(is_case_ignorable(0x0027));
  assert!(!is_case_ignorable(0x41));
}

#[test]
fn unicode_case_fold_equivalence() {
  let mut output = [0u32; 4];
  let length = case_fold_equiv(0x6B, true, &mut output);
  assert_eq!(&output[..length], &[0x004B, 0x006B, 0x212A]);

  let key = canonicalize_regex(0x6B, true);
  assert_eq!(key, canonicalize_regex(0x4B, true));
  assert_eq!(key, canonicalize_regex(0x212A, true));

  let length = case_fold_equiv(0x00DF, true, &mut output);
  assert_eq!(&output[..length], &[0x00DF, 0x1E9E]);

  let length = case_fold_equiv(0x0345, true, &mut output);
  assert_eq!(&output[..length], &[0x0345, 0x0399, 0x03B9, 0x1FBE]);
}

#[test]
fn legacy_case_fold_excludes_unicode_only_members() {
  let mut output = [0u32; 4];
  let length = case_fold_equiv(0x6B, false, &mut output);
  assert_eq!(&output[..length], &[0x004B, 0x006B]);
  assert_ne!(
    canonicalize_regex(0x212A, false),
    canonicalize_regex(0x6B, false)
  );

  let length = case_fold_equiv(0x73, false, &mut output);
  assert_eq!(&output[..length], &[0x0053, 0x0073]);
  assert_ne!(
    canonicalize_regex(0x017F, false),
    canonicalize_regex(0x73, false)
  );
}
