use rejs_unicode::{
  BinaryProperty, GeneralCategory, StringPropertyKind, binary_property_by_name, general_category,
  general_category_by_name, has_binary_property, is_general_category, is_id_continue, is_id_start,
  is_line_terminator, is_whitespace, script, script_by_name, script_extension, string_property,
  string_property_by_name,
};

#[test]
fn ecmascript_whitespace_and_line_terminator() {
  for cp in [
    0x09, 0x0B, 0x0C, 0x20, 0x00A0, 0x1680, 0x2000, 0x202F, 0x205F, 0x3000, 0xFEFF,
  ] {
    assert!(is_whitespace(cp), "{cp:#x} should be whitespace");
  }
  for cp in [0x0A, 0x0D, 0x85, 0x200B, 0x2028, 0x2029] {
    assert!(!is_whitespace(cp), "{cp:#x} should not be whitespace");
  }
  for cp in [0x0A, 0x0D, 0x2028, 0x2029] {
    assert!(
      is_line_terminator(cp),
      "{cp:#x} should be a line terminator"
    );
  }
  assert!(!is_line_terminator(0x20));
}

#[test]
fn ecmascript_identifier_predicates() {
  for cp in [
    b'$' as u32,
    b'_' as u32,
    b'a' as u32,
    b'Z' as u32,
    0x00E9,
    0x4E2D,
  ] {
    assert!(is_id_start(cp), "{cp:#x} should start an identifier");
  }
  assert!(!is_id_start(b'1' as u32));
  assert!(!is_id_start(0x0301));
  for cp in [
    b'$' as u32,
    b'_' as u32,
    b'0' as u32,
    b'a' as u32,
    0x0301,
    0x200C,
    0x200D,
  ] {
    assert!(is_id_continue(cp), "{cp:#x} should continue an identifier");
  }
  assert!(!is_id_continue(0x20));
}

#[test]
fn general_categories_and_groups() {
  assert_eq!(
    general_category(b'A' as u32),
    GeneralCategory::UppercaseLetter
  );
  assert_eq!(
    general_category(b'a' as u32),
    GeneralCategory::LowercaseLetter
  );
  assert_eq!(
    general_category(b'0' as u32),
    GeneralCategory::DecimalNumber
  );
  assert_eq!(general_category(0x0301), GeneralCategory::NonspacingMark);
  assert_eq!(general_category(0xD800), GeneralCategory::Surrogate);
  assert_eq!(general_category(0x10FFFF), GeneralCategory::Unassigned);
  assert_eq!(general_category(0x110000), GeneralCategory::Unassigned);

  assert!(is_general_category(b'A' as u32, GeneralCategory::Letter));
  assert!(is_general_category(
    b'A' as u32,
    GeneralCategory::CasedLetter
  ));
  assert!(!is_general_category(b'0' as u32, GeneralCategory::Letter));
  assert!(is_general_category(b'0' as u32, GeneralCategory::Number));
  assert!(is_general_category(0x00A0, GeneralCategory::Separator));
}

#[test]
fn binary_properties() {
  assert!(has_binary_property(b'A' as u32, BinaryProperty::Alphabetic));
  assert!(!has_binary_property(
    b'0' as u32,
    BinaryProperty::Alphabetic
  ));
  assert!(has_binary_property(0x212A, BinaryProperty::Alphabetic));
  assert!(has_binary_property(0x00A0, BinaryProperty::WhiteSpace));
  assert!(has_binary_property(0x00DF, BinaryProperty::Cased));
  assert!(has_binary_property(0x1F600, BinaryProperty::Emoji));
  assert!(has_binary_property(
    0x1F600,
    BinaryProperty::ExtendedPictographic
  ));
  assert!(has_binary_property(
    b'(' as u32,
    BinaryProperty::BidiMirrored
  ));
  assert!(!has_binary_property(
    b'A' as u32,
    BinaryProperty::BidiMirrored
  ));
  assert!(has_binary_property(
    b'A' as u32,
    BinaryProperty::ChangesWhenNfkcCasefolded
  ));
  assert!(!has_binary_property(
    b'a' as u32,
    BinaryProperty::ChangesWhenNfkcCasefolded
  ));
  assert!(!has_binary_property(0x110000, BinaryProperty::Any));
}

#[test]
fn script_and_script_extensions() {
  let latin = script_by_name("Latin").expect("Latin alias");
  assert_eq!(script_by_name("Latn"), Some(latin));
  assert_eq!(script(b'A' as u32), latin);

  let inherited = script_by_name("Zinh").expect("Inherited alias");
  assert_eq!(script(0x0301), inherited);

  let han = script_by_name("Hani").expect("Han alias");
  assert_eq!(script(0x4E00), han);

  let extension = script_extension(0x3001);
  for name in ["Bopo", "Hang", "Hani", "Hira", "Kana", "Mong", "Yiii"] {
    let member = script_by_name(name).expect("script alias");
    assert!(extension.contains(member), "{name} should extend U+3001");
  }
  assert!(!extension.contains(latin));
  assert_eq!(extension.iter().count(), 7);

  let plain = script_extension(b'A' as u32);
  assert_eq!(plain.iter().collect::<Vec<_>>(), [latin]);
}

#[test]
fn property_name_lookup() {
  assert_eq!(
    binary_property_by_name("Alpha"),
    Some(BinaryProperty::Alphabetic)
  );
  assert_eq!(
    binary_property_by_name("Alphabetic"),
    Some(BinaryProperty::Alphabetic)
  );
  assert_eq!(
    general_category_by_name("Lu"),
    Some(GeneralCategory::UppercaseLetter)
  );
  assert_eq!(
    general_category_by_name("Uppercase_Letter"),
    Some(GeneralCategory::UppercaseLetter)
  );
  assert_eq!(
    string_property_by_name("RGI_Emoji"),
    Some(StringPropertyKind::RgiEmoji)
  );
  assert_eq!(binary_property_by_name("Not_A_Property"), None);
  assert_eq!(general_category_by_name("Not_A_Category"), None);
  assert_eq!(script_by_name("Not_A_Script"), None);
  assert_eq!(script_by_name("Hrkt"), None);
  assert_eq!(script_by_name("Katakana_Or_Hiragana"), None);
}

#[test]
fn properties_of_strings() {
  let basic = string_property(StringPropertyKind::BasicEmoji);
  assert!(basic.contains_char(0x1F600));
  assert!(basic.contains_sequence(&[0x00A9, 0xFE0F]));
  assert!(!basic.contains_sequence(&[0x00A9]));

  let keycap = string_property(StringPropertyKind::EmojiKeycapSequence);
  assert!(keycap.contains_sequence(&[0x0031, 0xFE0F, 0x20E3]));

  let flag = string_property(StringPropertyKind::RgiEmojiFlagSequence);
  assert!(flag.contains_sequence(&[0x1F1E6, 0x1F1E8]));

  let modifier = string_property(StringPropertyKind::RgiEmojiModifierSequence);
  assert!(modifier.contains_sequence(&[0x1F44D, 0x1F3FB]));

  let tag = string_property(StringPropertyKind::RgiEmojiTagSequence);
  assert!(tag.contains_sequence(&[
    0x1F3F4, 0xE0067, 0xE0062, 0xE0065, 0xE006E, 0xE0067, 0xE007F,
  ]));

  let zwj = string_property(StringPropertyKind::RgiEmojiZwjSequence);
  assert!(zwj.contains_sequence(&[0x1F468, 0x200D, 0x1F469, 0x200D, 0x1F467]));

  let rgi = string_property(StringPropertyKind::RgiEmoji);
  assert!(rgi.contains_char(0x1F600));
  assert!(rgi.contains_sequence(&[0x1F1E6, 0x1F1E8]));
  assert!(rgi.contains_sequence(&[0x1F468, 0x200D, 0x1F469, 0x200D, 0x1F467]));

  let mut previous = 0;
  for (start, end) in rgi.range_li() {
    assert!(start > previous);
    assert!(start <= end);
    previous = end;
  }
  let sequence_li = rgi
    .sequence_li()
    .map(|sequence| sequence.iter().collect::<Vec<_>>())
    .collect::<Vec<_>>();
  assert!(sequence_li.windows(2).all(|window| window[0] < window[1]));
}
