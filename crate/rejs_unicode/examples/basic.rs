use rejs_unicode::{
  BinaryProperty, NormalForm, case_fold_equiv, has_binary_property, is_id_start, normalize,
  to_lower,
};

fn main() {
  assert!(is_id_start('中' as u32));
  assert!(has_binary_property('A' as u32, BinaryProperty::Alphabetic));

  let mut lower = [0u32; 3];
  assert_eq!(to_lower(0x03A3, &mut lower), 1);
  assert_eq!(lower[0], 0x03C3);

  let mut equivalent = [0u32; 4];
  let count = case_fold_equiv(0x006B, true, &mut equivalent);
  assert_eq!(&equivalent[..count], &[0x004B, 0x006B, 0x212A]);

  let mut output = Vec::new();
  normalize(NormalForm::Nfd, &[0x00E9], &mut output);
  assert_eq!(output, [0x0065, 0x0301]);
}
