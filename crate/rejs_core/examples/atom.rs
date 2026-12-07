//! Demonstrates fixed atoms, inline array indices and cross-encoding dedup.

use rejs_core::{AtomId, AtomTable, predefined};

fn main() {
  let mut table = AtomTable::new();

  // Builtin names resolve to compile-time ids and never enter the table.
  let length = table.intern_latin1(b"length");
  assert_eq!(Some(length), predefined::string_atom("length"));
  assert_eq!(table.atom_count(), 0);

  // Canonical array index strings share the inline encoding.
  let index = table.intern_latin1(b"123");
  assert_eq!(index, AtomId::try_from_inline_index(123).unwrap());
  assert_eq!(table.as_array_index(index), Some(123));

  // High indices are interned and flagged instead of being folded into bit 31.
  let high = table.intern_latin1(b"2147483648");
  assert_eq!(table.as_array_index(high), Some(2_147_483_648));
  assert_eq!(high.as_inline_index(), None);

  // Latin1 and UTF-16 spellings of the same text share one id.
  let latin1 = table.intern_latin1(b"abc");
  let utf16 = table.intern_utf16(&[0x61, 0x62, 0x63]);
  assert_eq!(latin1, utf16);

  // Symbols and private names live in their own namespaces.
  let iterator = predefined::well_known_symbol("Symbol.iterator").unwrap();
  assert_ne!(table.intern_latin1(b"Symbol.iterator"), iterator);
  assert_ne!(
    table.intern_symbol("iterator"),
    table.intern_private("iterator")
  );

  println!("runtime slots: {}", table.atom_count());
}
