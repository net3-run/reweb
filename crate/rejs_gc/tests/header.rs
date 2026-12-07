use rejs_gc::{CellKind, Color, GcHeader, HEADER_SIZE, align8, total_size};

#[test]
fn normal_header_round_trips_every_field() {
  let mut header = GcHeader::new(CellKind::Obj, 64, 0xABCD);
  assert!(!header.is_forwarded());
  assert_eq!(header.raw() & 1, 0);
  assert_eq!(header.kind(), CellKind::Obj);
  assert_eq!(header.byte_len(), 64);
  assert_eq!(header.flag(), 0xABCD);
  assert_eq!(header.color(), Color::White);
  assert!(!header.is_old());
  assert!(!header.is_large());
  assert!(!header.has_finalizer());
  assert!(!header.has_external_userdata());
  assert!(!header.is_pinned());

  header.set_color(Color::Gray);
  assert_eq!(header.color(), Color::Gray);
  assert_eq!((header.raw() >> 1) & 0b11, 1);
  header.set_color(Color::Black);
  assert_eq!(header.color(), Color::Black);

  header.set_old();
  header.set_large();
  header.set_finalizer();
  header.set_external_userdata();
  header.set_pinned();
  assert!(header.is_old());
  assert!(header.is_large());
  assert!(header.has_finalizer());
  assert!(header.has_external_userdata());
  assert!(header.is_pinned());
  assert_eq!(header.raw() & 1, 0);

  header.set_kind(CellKind::WasmItem);
  header.set_byte_len(4096);
  header.set_flag(0xFFFF);
  assert_eq!(header.kind(), CellKind::WasmItem);
  assert_eq!(header.byte_len(), 4096);
  assert_eq!(header.flag(), 0xFFFF);
  assert_eq!(header.raw() & 1, 0);
}

#[test]
fn header_bit_positions_match_the_layout() {
  let header = GcHeader::new(CellKind::Func, 0xFFFF_FFF8, 0x1234);
  let raw = header.raw();
  assert_eq!(raw & 1, 0);
  assert_eq!((raw >> 8) & 0xFF, CellKind::Func as u64);
  assert_eq!((raw >> 16) & 0xFFFF_FFFF, 0xFFFF_FFF8);
  assert_eq!((raw >> 48) & 0xFFFF, 0x1234);

  let header = GcHeader::new(CellKind::Str, 64, 0);
  assert_eq!(header.raw() & 0b1110, 0, "white mark");
  let mut gray = header;
  gray.set_color(Color::Gray);
  assert_eq!((gray.raw() >> 1) & 0b11, 1);
  let mut black = header;
  black.set_color(Color::Black);
  assert_eq!((black.raw() >> 1) & 0b11, 2);
  assert_eq!((gray.raw() >> 3) & 1, 0, "color does not touch bit 3");
}

#[test]
fn forwarding_encodes_every_aligned_address_without_collision() {
  let addr_li = [
    0usize,
    8,
    0x1000,
    1 << 32,
    (1usize << 48) - 8,
    0xAAAA_AAAA_AAAA_AAA8,
    0x5555_5555_5555_5558,
    usize::MAX & !7,
  ];
  for addr in addr_li {
    let header = GcHeader::forwarded_addr(addr);
    assert!(header.is_forwarded());
    assert_eq!(header.forwarding_addr(), addr);
    assert_eq!(header.raw(), (addr as u64) | 1);
  }
}

#[test]
fn forwarding_never_collides_with_a_regular_header() {
  let mut header = GcHeader::new(CellKind::Obj, 8, 0);
  for addr in [8usize, 0xDEAD_BEEF_0000_0008, (usize::MAX & !7) - 8] {
    header.set_forwarded_addr(addr);
    assert!(header.is_forwarded());
    assert_eq!(header.forwarding_addr(), addr);
    assert_eq!(header.raw() & 1, 1);
  }
}

#[test]
fn sizes_are_eight_byte_aligned() {
  assert_eq!(HEADER_SIZE, 8);
  assert_eq!(total_size(0), 8);
  assert_eq!(total_size(1), 16);
  assert_eq!(total_size(8), 16);
  assert_eq!(total_size(9), 24);
  assert_eq!(total_size(24), 32);
  assert_eq!(align8(usize::MAX), usize::MAX & !7);
  assert_eq!(total_size(usize::MAX), usize::MAX & !7);
}
