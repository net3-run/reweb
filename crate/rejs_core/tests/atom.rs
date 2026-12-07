use rejs_core::{
  AtomId, AtomKind, AtomStr, AtomTable, MAX_ARRAY_INDEX,
  predefined::{
    PREDEFINED_COUNT, PREDEFINED_STRING_COUNT, kind_of, name_of, string_atom, well_known_symbol,
  },
};

const WELL_KNOWN_SYMBOL_LI: [&str; 15] = [
  "Symbol.asyncDispose",
  "Symbol.asyncIterator",
  "Symbol.dispose",
  "Symbol.hasInstance",
  "Symbol.isConcatSpreadable",
  "Symbol.iterator",
  "Symbol.match",
  "Symbol.matchAll",
  "Symbol.replace",
  "Symbol.search",
  "Symbol.species",
  "Symbol.split",
  "Symbol.toPrimitive",
  "Symbol.toStringTag",
  "Symbol.unscopables",
];

#[test]
fn inline_index_round_trip() {
  let index_li = [0u32, 1, 7, 123, 1024, 0x00FF_FFFF, 0x7FFF_FFFE, 0x7FFF_FFFF];
  for index in index_li {
    let id = AtomId::try_from_inline_index(index).expect("index fits the inline region");
    assert_eq!(id.as_inline_index(), Some(index));
    assert_eq!(id.to_bits(), 0x8000_0000 | index);
    assert_eq!(AtomId::from_bits(id.to_bits()), id);
  }
  assert!(AtomId::try_from_inline_index(0x8000_0000).is_none());
  assert!(AtomId::try_from_inline_index(u32::MAX).is_none());
}

#[test]
fn canonical_index_string_reduces_to_inline() {
  let mut table = AtomTable::new();
  let case_li = [
    ("0", 0u32),
    ("7", 7),
    ("123", 123),
    ("2147483646", 0x7FFF_FFFE),
    ("2147483647", 0x7FFF_FFFF),
  ];
  for (text, index) in case_li {
    let id = table.intern_latin1(text.as_bytes());
    assert_eq!(Some(id), AtomId::try_from_inline_index(index));
    assert_eq!(table.as_array_index(id), Some(index));
    // Inline indices carry no text; formatting must go through itoa.
    assert_eq!(table.atom_str(id), None);
    assert_eq!(table.atom_kind(id), Some(AtomKind::String));
    assert_eq!(table.intern_latin1(text.as_bytes()), id);
  }
  assert_eq!(table.atom_count(), 0);
}

#[test]
fn high_array_index_is_flagged_not_inline() {
  let mut table = AtomTable::new();
  let low = table.intern_latin1(b"2147483647");
  let high = table.intern_latin1(b"2147483648");
  let max = table.intern_latin1(b"4294967294");
  let neighbour = table.intern_latin1(b"2147483646");

  assert_ne!(high, max);
  assert_ne!(high, low);
  assert_ne!(high, neighbour);
  assert_eq!(high.as_inline_index(), None);
  assert_eq!(max.as_inline_index(), None);
  assert_eq!(table.as_array_index(high), Some(2_147_483_648));
  assert_eq!(table.as_array_index(max), Some(MAX_ARRAY_INDEX));
  assert_eq!(table.as_array_index(low), Some(0x7FFF_FFFF));
  assert_eq!(table.as_array_index(neighbour), Some(0x7FFF_FFFE));

  // Canonical text is unique per value, so repeated interning reuses the slot.
  assert_eq!(table.intern_latin1(b"2147483648"), high);
  assert_eq!(table.atom_str(high), Some(AtomStr::Latin1(b"2147483648")));
  assert_eq!(table.atom_str(max), Some(AtomStr::Latin1(b"4294967294")));
  assert_eq!(table.atom_count(), 2);
}

#[test]
fn non_index_strings_stay_strings() {
  let mut table = AtomTable::new();
  let text_li = [
    "4294967295",
    "4294967296",
    "01",
    "00",
    "-1",
    "-0",
    "+1",
    "1.5",
    "1e3",
    " 1",
    "1 ",
    "",
    "2147483648x",
  ];
  for text in text_li {
    let id = table.intern_latin1(text.as_bytes());
    assert_eq!(table.as_array_index(id), None, "{text:?} is not an index");
    assert_eq!(table.atom_str(id), Some(AtomStr::Latin1(text.as_bytes())));
  }
  // Fullwidth digits are not ASCII digits and never denote an index.
  let fullwidth = table.intern_utf16(&[0xFF10, 0xFF11]);
  assert_eq!(table.as_array_index(fullwidth), None);
  // "4294967295" is a plain string even though it equals u32::MAX.
  assert_ne!(
    table.intern_latin1(b"4294967295"),
    table.intern_latin1(b"4294967294")
  );
}

#[test]
fn cross_encoding_dedup() {
  let mut table = AtomTable::new();
  assert_eq!(
    table.intern_latin1(b"abc"),
    table.intern_utf16(&[97, 98, 99])
  );
  assert_eq!(table.intern_latin1(&[0xE9]), table.intern_utf16(&[0xE9]));

  // The UTF-16 spelling of a canonical index collapses to the inline id.
  assert_eq!(
    table.intern_utf16(&[0x31, 0x32, 0x33]),
    AtomId::try_from_inline_index(123).unwrap()
  );
  let high_unit_li: Vec<u16> = "2147483648".encode_utf16().collect();
  assert_eq!(
    table.intern_utf16(&high_unit_li),
    table.intern_latin1(b"2147483648")
  );

  // A builtin name is fixed regardless of the encoding used to intern it.
  let length = string_atom("length").unwrap();
  assert_eq!(table.intern_latin1(b"length"), length);
  let unit_li: Vec<u16> = "length".encode_utf16().collect();
  assert_eq!(table.intern_utf16(&unit_li), length);

  let han = table.intern_utf16(&[0x4E2D]);
  assert_eq!(table.intern_utf16(&[0x4E2D]), han);
  assert_eq!(table.atom_str(han), Some(AtomStr::Utf16(&[0x4E2D])));
  assert_eq!(table.atom_kind(han), Some(AtomKind::String));
  assert_eq!(table.atom_count(), 4);
}

#[test]
fn predefined_table_is_bijective_and_namespace_split() {
  let table = AtomTable::new();
  for raw in 0..PREDEFINED_COUNT {
    let id = AtomId::from_bits(raw);
    let text = name_of(id).expect("every fixed id has text");
    assert_eq!(table.as_array_index(id), None);
    assert_eq!(table.atom_str(id), Some(AtomStr::Latin1(text.as_bytes())));
    if raw < PREDEFINED_STRING_COUNT {
      assert_eq!(string_atom(text), Some(id));
      assert_eq!(kind_of(id), Some(AtomKind::String));
      assert_eq!(well_known_symbol(text), None);
    } else {
      assert_eq!(well_known_symbol(text), Some(id));
      assert_eq!(kind_of(id), Some(AtomKind::Symbol));
      assert_eq!(string_atom(text), None);
    }
  }
  let first_slot = AtomId::from_bits(PREDEFINED_COUNT);
  assert!(name_of(first_slot).is_none());
  assert!(kind_of(first_slot).is_none());
  assert_eq!(table.atom_str(first_slot), None);
  assert_eq!(table.atom_kind(first_slot), None);
  // Fixed atoms never enter the runtime table.
  assert_eq!(table.atom_count(), 0);
}

#[test]
fn well_known_symbol_ids_are_stable() {
  let mut seen_li = Vec::new();
  for name in WELL_KNOWN_SYMBOL_LI {
    let id = well_known_symbol(name).expect("symbol is predefined");
    assert_eq!(well_known_symbol(name), Some(id));
    let raw = id.to_bits();
    assert!(
      (PREDEFINED_STRING_COUNT..PREDEFINED_COUNT).contains(&raw),
      "{name} lives in the symbol segment"
    );
    assert_eq!(name_of(id), Some(name));
    assert!(!seen_li.contains(&id), "{name} has a duplicate id");
    seen_li.push(id);
  }
  for name in ["iterator", "Symbol.nope", "Symbol.Iterator"] {
    assert!(well_known_symbol(name).is_none(), "{name}");
  }
  // The ES2026 additions are present.
  assert!(well_known_symbol("Symbol.dispose").is_some());
  assert!(well_known_symbol("Symbol.asyncDispose").is_some());
}

#[test]
fn symbol_and_private_namespaces_are_isolated() {
  let mut table = AtomTable::new();
  let string = table.intern_latin1(b"iterator");
  let well_known = well_known_symbol("Symbol.iterator").unwrap();
  let private_a = table.intern_private("iterator");
  let private_b = table.intern_private("iterator");
  let symbol_a = table.intern_symbol("iterator");
  let symbol_b = table.intern_symbol("iterator");

  assert_ne!(string, well_known);
  assert_ne!(string, private_a);
  assert_ne!(string, symbol_a);
  assert_ne!(well_known, private_a);
  assert_ne!(well_known, symbol_a);
  assert_ne!(private_a, symbol_a);
  // Symbols and private declarations each carry their own identity.
  assert_ne!(symbol_a, symbol_b);
  assert_ne!(private_a, private_b);
  // A runtime symbol with a well-known description is still a distinct atom.
  assert_ne!(table.intern_symbol("Symbol.iterator"), well_known);

  assert_eq!(table.atom_kind(string), Some(AtomKind::String));
  assert_eq!(table.atom_kind(well_known), Some(AtomKind::Symbol));
  assert_eq!(table.atom_kind(private_a), Some(AtomKind::Private));
  assert_eq!(table.atom_kind(symbol_a), Some(AtomKind::Symbol));
  assert_eq!(table.as_array_index(symbol_a), None);
  assert_eq!(
    table.atom_str(private_a),
    Some(AtomStr::Latin1(b"iterator"))
  );

  // Numeric text in a non-string namespace is never an array index.
  let numeric_symbol = table.intern_symbol("2147483648");
  let numeric_private = table.intern_private("2147483648");
  assert_eq!(table.as_array_index(numeric_symbol), None);
  assert_eq!(table.as_array_index(numeric_private), None);
  assert_eq!(table.atom_kind(numeric_symbol), Some(AtomKind::Symbol));
  assert_eq!(table.atom_kind(numeric_private), Some(AtomKind::Private));
  assert_eq!(
    table.atom_str(numeric_private),
    Some(AtomStr::Latin1(b"2147483648"))
  );

  // The plain string spelling of a well-known description is not a symbol.
  let description = table.intern_latin1(b"Symbol.iterator");
  assert_eq!(table.atom_kind(description), Some(AtomKind::String));
  assert_ne!(description, well_known);
}

#[test]
fn non_ascii_private_name_is_utf16_and_unique() {
  let mut table = AtomTable::new();
  let first = table.intern_private("字段");
  let second = table.intern_private("字段");
  assert_ne!(first, second);
  assert_eq!(table.atom_kind(first), Some(AtomKind::Private));
  let unit_li: Vec<u16> = "字段".encode_utf16().collect();
  assert_eq!(table.atom_str(first), Some(AtomStr::Utf16(&unit_li)));
  assert_eq!(table.atom_str(second), Some(AtomStr::Utf16(&unit_li)));
}

#[test]
fn sweep_reclaims_slots_and_compacts_buffers() {
  let mut table = AtomTable::new();
  let keep = table.intern_symbol("keep");
  table.mark_atom(keep);
  let mut dead_li = Vec::new();
  for index in 0..64u32 {
    let text = format!("temporary_symbol_description_{index:02}");
    dead_li.push(table.intern_symbol(&text));
  }
  let before = table.buffer_byte_len();
  assert_eq!(table.atom_count(), 65);

  assert_eq!(table.sweep_unmarked(), 64);
  assert_eq!(table.atom_count(), 1);
  assert!(table.buffer_byte_len() < before);
  assert_eq!(table.atom_str(keep), Some(AtomStr::Latin1(b"keep")));
  for &dead in &dead_li {
    assert_eq!(table.atom_str(dead), None);
  }

  // Sweep cleared the mark, so the survivor dies on the next cycle.
  assert_eq!(table.sweep_unmarked(), 1);
  assert_eq!(table.atom_count(), 0);
  assert_eq!(table.buffer_byte_len(), 0);

  // The free list recycles the reclaimed slot for a new atom.
  let recycled = table.intern_symbol("recycled");
  assert_eq!(recycled, keep);
  assert_eq!(table.atom_str(recycled), Some(AtomStr::Latin1(b"recycled")));
  assert_eq!(table.atom_count(), 1);
}

#[test]
fn sweep_keeps_live_slots_in_place() {
  let mut table = AtomTable::new();
  let dead_first = table.intern_symbol("dead_first");
  let live_string = table.intern_latin1(b"live_string");
  let live_symbol = table.intern_symbol("live_symbol");
  table.mark_atom(live_symbol);
  let dead_last = table.intern_symbol("dead_last");
  let before = table.buffer_byte_len();

  assert_eq!(table.sweep_unmarked(), 2);
  assert_eq!(table.atom_count(), 2);
  assert_eq!(table.buffer_byte_len(), before);
  assert_eq!(
    table.atom_str(live_string),
    Some(AtomStr::Latin1(b"live_string"))
  );
  assert_eq!(
    table.atom_str(live_symbol),
    Some(AtomStr::Latin1(b"live_symbol"))
  );
  assert_eq!(table.atom_kind(live_string), Some(AtomKind::String));
  assert_eq!(table.atom_str(dead_first), None);
  assert_eq!(table.atom_str(dead_last), None);

  // Reusing a reclaimed slot must not disturb any live id.
  let recycled = table.intern_symbol("recycled");
  assert_eq!(recycled, dead_last);
  assert_eq!(
    table.atom_str(live_string),
    Some(AtomStr::Latin1(b"live_string"))
  );
  assert_eq!(
    table.atom_str(live_symbol),
    Some(AtomStr::Latin1(b"live_symbol"))
  );
  assert_eq!(table.atom_count(), 3);
}

#[test]
fn sweep_keeps_fragments_below_the_compaction_threshold() {
  let mut table = AtomTable::new();
  let live_text = "k".repeat(100);
  let live = table.intern_symbol(&live_text);
  table.mark_atom(live);
  let dead = table.intern_symbol("0123456789");
  let before = table.buffer_byte_len();
  assert_eq!(before, 110);

  assert_eq!(table.sweep_unmarked(), 1);
  // Ten dead bytes do not outweigh a hundred live bytes, so the buffer stays.
  assert_eq!(table.buffer_byte_len(), before);
  assert_eq!(
    table.atom_str(live),
    Some(AtomStr::Latin1(live_text.as_bytes()))
  );
  assert_eq!(table.atom_str(dead), None);
}

#[test]
fn sweep_compacts_utf16_buffer() {
  let mut table = AtomTable::new();
  let keep = table.intern_symbol("中");
  table.mark_atom(keep);
  for _ in 0..100 {
    table.intern_symbol("汉");
  }
  let before = table.buffer_byte_len();
  assert_eq!(before, 101 * 2);

  assert_eq!(table.sweep_unmarked(), 100);
  assert_eq!(table.buffer_byte_len(), 2);
  assert_eq!(table.atom_str(keep), Some(AtomStr::Utf16(&[0x4E2D])));
}

#[test]
fn long_utf16_uses_both_branches() {
  let mut table = AtomTable::new();
  let ascii_text = "x".repeat(200);
  let ascii_unit_li: Vec<u16> = ascii_text.encode_utf16().collect();
  let narrow = table.intern_utf16(&ascii_unit_li);
  assert_eq!(narrow, table.intern_latin1(ascii_text.as_bytes()));
  assert_eq!(
    table.atom_str(narrow),
    Some(AtomStr::Latin1(ascii_text.as_bytes()))
  );
  assert_eq!(table.atom_kind(narrow), Some(AtomKind::String));

  let wide_text = vec![0x4E2D; 200];
  let wide = table.intern_utf16(&wide_text);
  assert_eq!(table.intern_utf16(&wide_text), wide);
  assert_eq!(table.atom_str(wide), Some(AtomStr::Utf16(&wide_text)));
  assert_eq!(table.atom_count(), 2);
}

#[test]
fn atom_str_formats_across_encodings() {
  let mut table = AtomTable::new();
  let latin1 = table.intern_latin1(b"foo\xE9");
  assert_eq!(table.atom_str(latin1).unwrap().to_string(), "foo\u{E9}");
  let wide = table.intern_utf16(&[0x4E2D, 0x6587]);
  assert_eq!(
    table.atom_str(wide).unwrap().to_string(),
    "\u{4E2D}\u{6587}"
  );
  let lone = table.intern_utf16(&[0xD800]);
  assert_eq!(table.atom_str(lone).unwrap().to_string(), "\u{FFFD}");
}

#[test]
fn mixed_interning_survives_sweep_cycles() {
  let mut table = AtomTable::new();
  let string_a = table.intern_latin1(b"alpha");
  let string_b = table.intern_latin1(b"beta");
  let high = table.intern_latin1(b"4294967294");
  let alpha_unit_li: Vec<u16> = "alpha".encode_utf16().collect();

  for round in 0..8u32 {
    let live_symbol = table.intern_symbol("live");
    table.mark_atom(live_symbol);
    let mut dead_li = Vec::new();
    for index in 0..16u32 {
      let text = format!("dead_{round}_{index}");
      dead_li.push(table.intern_symbol(&text));
    }

    // Dedup must keep returning the original ids across slot churn.
    assert_eq!(table.intern_latin1(b"alpha"), string_a);
    assert_eq!(table.intern_utf16(&alpha_unit_li), string_a);
    assert_eq!(table.intern_latin1(b"beta"), string_b);
    assert_eq!(table.intern_latin1(b"4294967294"), high);

    // The previous round's live symbol is no longer marked in later rounds.
    let expected_dead = if round == 0 { 16 } else { 17 };
    assert_eq!(table.sweep_unmarked(), expected_dead);
    assert_eq!(table.atom_str(string_a), Some(AtomStr::Latin1(b"alpha")));
    assert_eq!(table.atom_str(string_b), Some(AtomStr::Latin1(b"beta")));
    assert_eq!(table.atom_str(high), Some(AtomStr::Latin1(b"4294967294")));
    assert_eq!(table.as_array_index(high), Some(MAX_ARRAY_INDEX));
    assert_eq!(table.atom_kind(live_symbol), Some(AtomKind::Symbol));
    assert_eq!(table.atom_str(live_symbol), Some(AtomStr::Latin1(b"live")));
    for dead in dead_li {
      assert_eq!(table.atom_str(dead), None);
    }

    // A new string recycles a freed slot and still deduplicates afterwards.
    let fresh_text = format!("fresh_{round}");
    let fresh = table.intern_latin1(fresh_text.as_bytes());
    assert_eq!(table.intern_latin1(fresh_text.as_bytes()), fresh);
    assert_eq!(
      table.atom_str(fresh),
      Some(AtomStr::Latin1(fresh_text.as_bytes()))
    );
  }
}

#[test]
fn plain_strings_ignore_marks() {
  let mut table = AtomTable::new();
  let string = table.intern_latin1(b"durable");
  assert_eq!(table.sweep_unmarked(), 0);
  assert_eq!(table.atom_str(string), Some(AtomStr::Latin1(b"durable")));
  assert_eq!(table.atom_count(), 1);
}
