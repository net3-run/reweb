//! Compact eight-byte cell header with a collision-free forwarding tag.
//!
//! A cell starts with a [`GcHeader`]. Bit 0 selects between the two layouts:
//!
//! - `word & 1 == 0`: an ordinary header carrying the tricolor mark, generation
//!   and layout flags, the cell kind, the total byte length and sixteen bits of
//!   subclass flags.
//! - `word & 1 == 1`: a forwarding pointer. `word & !1` is the complete
//!   eight-byte-aligned destination address, so every address bit is preserved
//!   and the tag can never collide with a regular header.

use core::{
  fmt::{Debug, Formatter, Result as FmtResult},
  mem::{align_of, size_of},
  ptr::with_exposed_provenance_mut,
};

use strum::FromRepr;

/// Number of cells in the static `CellOps` dispatch table.
pub const CELL_KIND_CAP: usize = 32;

/// Size of [`GcHeader`] in bytes.
pub const HEADER_SIZE: usize = size_of::<GcHeader>();

const FORWARD_BIT: u64 = 1;
const COLOR_SHIFT: u32 = 1;
const COLOR_MASK: u64 = 0b11 << COLOR_SHIFT;
const OLD_BIT: u64 = 1 << 3;
const LARGE_BIT: u64 = 1 << 4;
const FINALIZER_BIT: u64 = 1 << 5;
const EXTERNAL_BIT: u64 = 1 << 6;
const PINNED_BIT: u64 = 1 << 7;
const KIND_SHIFT: u32 = 8;
const KIND_MASK: u64 = 0xFF << KIND_SHIFT;
const LEN_SHIFT: u32 = 16;
const LEN_MASK: u64 = 0xFFFF_FFFF << LEN_SHIFT;
const FLAG_SHIFT: u32 = 48;
const FLAG_MASK: u64 = 0xFFFF << FLAG_SHIFT;

/// Tricolor mark recorded in header bits `[2:1]`.
#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Color {
  White = 0,
  Gray = 1,
  Black = 2,
}

impl Color {
  #[inline]
  const fn from_word(word: u64) -> Self {
    match (word & COLOR_MASK) >> COLOR_SHIFT {
      0 => Self::White,
      1 => Self::Gray,
      2 => Self::Black,
      _ => Self::White,
    }
  }
}

/// Concrete heap cell type stored in header bits `[15:8]`.
///
/// The discriminant doubles as the index into the fixed `CellOps` table. The
/// value must stay below [`CELL_KIND_CAP`]; `Unset` is reserved for slots that
/// were never initialised.
#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, PartialEq, FromRepr)]
pub enum CellKind {
  Unset = 0,
  Str = 1,
  Obj = 2,
  Array = 3,
  Func = 4,
  Env = 5,
  Upvalue = 6,
  AccessorPair = 7,
  PropStore = 8,
  ElemStore = 9,
  BigInt = 10,
  ArrayBuf = 11,
  TypedArray = 12,
  Map = 13,
  Set = 14,
  WeakMap = 15,
  WeakSet = 16,
  WeakRef = 17,
  FinalizationReg = 18,
  Proxy = 19,
  Promise = 20,
  Generator = 21,
  RegExp = 22,
  Temporal = 23,
  WasmItem = 24,
}

impl CellKind {
  /// Decodes a raw kind byte, falling back to [`CellKind::Unset`].
  #[inline]
  pub fn from_byte(byte: u8) -> Self {
    Self::from_repr(byte).unwrap_or(Self::Unset)
  }
}

/// The single machine word that precedes every managed cell.
#[repr(C)]
#[derive(Clone, Copy, Eq, PartialEq)]
pub struct GcHeader {
  word: u64,
}

impl GcHeader {
  /// Builds a white, young, non-large header.
  #[inline]
  pub const fn new(kind: CellKind, byte_len: u32, flag: u16) -> Self {
    debug_assert!(byte_len as usize >= HEADER_SIZE);
    debug_assert!(byte_len as usize & 7 == 0);
    Self {
      word: ((kind as u64) << KIND_SHIFT)
        | ((byte_len as u64) << LEN_SHIFT)
        | ((flag as u64) << FLAG_SHIFT),
    }
  }

  /// Wraps a raw header word.
  #[inline]
  pub const fn from_raw(word: u64) -> Self {
    Self { word }
  }

  /// Returns the raw header word.
  #[inline]
  pub const fn raw(self) -> u64 {
    self.word
  }

  /// Whether this word is a forwarding pointer instead of a normal header.
  #[inline]
  pub const fn is_forwarded(self) -> bool {
    self.word & FORWARD_BIT != 0
  }

  /// Destination address of a forwarding header.
  #[inline]
  pub const fn forwarding_addr(self) -> usize {
    debug_assert!(self.is_forwarded());
    (self.word & !FORWARD_BIT) as usize
  }

  /// Destination pointer of a forwarding header.
  #[inline]
  pub fn forwarding_target(self) -> *mut Self {
    with_exposed_provenance_mut(self.forwarding_addr())
  }

  /// Turns this header into a forwarding header pointing at `target`.
  #[inline]
  pub fn set_forwarded(&mut self, target: *mut Self) {
    self.set_forwarded_addr(target.expose_provenance());
  }

  /// Turns this header into a forwarding header pointing at an aligned address.
  #[inline]
  pub fn set_forwarded_addr(&mut self, addr: usize) {
    debug_assert_eq!(addr & 7, 0, "forwarding targets are eight-byte aligned");
    self.word = addr as u64 | FORWARD_BIT;
  }

  /// Builds a forwarding header for `target`.
  #[inline]
  pub fn forwarded(target: *mut Self) -> Self {
    Self::forwarded_addr(target.expose_provenance())
  }

  /// Builds a forwarding header for an aligned address.
  #[inline]
  pub fn forwarded_addr(addr: usize) -> Self {
    let mut header = Self { word: 0 };
    header.set_forwarded_addr(addr);
    header
  }

  /// Tricolor mark stored in bits `[2:1]`.
  #[inline]
  pub const fn color(self) -> Color {
    Color::from_word(self.word)
  }

  /// Overwrites the tricolor mark.
  #[inline]
  pub fn set_color(&mut self, color: Color) {
    self.word = (self.word & !COLOR_MASK) | ((color as u64) << COLOR_SHIFT);
  }

  /// Whether the cell lives in the old generation.
  #[inline]
  pub const fn is_old(self) -> bool {
    self.word & OLD_BIT != 0
  }

  /// Marks the cell as old-generation.
  #[inline]
  pub fn set_old(&mut self) {
    self.word |= OLD_BIT;
  }

  /// Whether the cell is a large object allocation.
  #[inline]
  pub const fn is_large(self) -> bool {
    self.word & LARGE_BIT != 0
  }

  /// Marks the cell as a large object.
  #[inline]
  pub fn set_large(&mut self) {
    self.word |= LARGE_BIT;
  }

  /// Whether a finalizer must run before the cell is reclaimed.
  #[inline]
  pub const fn has_finalizer(self) -> bool {
    self.word & FINALIZER_BIT != 0
  }

  /// Requests finalization for the cell.
  #[inline]
  pub fn set_finalizer(&mut self) {
    self.word |= FINALIZER_BIT;
  }

  /// Whether the cell carries a native host pointer.
  #[inline]
  pub const fn has_external_userdata(self) -> bool {
    self.word & EXTERNAL_BIT != 0
  }

  /// Records a native host pointer on the cell.
  #[inline]
  pub fn set_external_userdata(&mut self) {
    self.word |= EXTERNAL_BIT;
  }

  /// Whether the cell must not be moved by a compacting collection.
  #[inline]
  pub const fn is_pinned(self) -> bool {
    self.word & PINNED_BIT != 0
  }

  /// Pins the cell.
  #[inline]
  pub fn set_pinned(&mut self) {
    self.word |= PINNED_BIT;
  }

  /// Raw kind byte stored in bits `[15:8]`.
  #[inline]
  pub const fn kind_byte(self) -> u8 {
    ((self.word & KIND_MASK) >> KIND_SHIFT) as u8
  }

  /// Cell kind stored in bits `[15:8]`.
  #[inline]
  pub fn kind(self) -> CellKind {
    CellKind::from_byte(self.kind_byte())
  }

  /// Overwrites the cell kind.
  #[inline]
  pub fn set_kind(&mut self, kind: CellKind) {
    self.word = (self.word & !KIND_MASK) | ((kind as u64) << KIND_SHIFT);
  }

  /// Total allocation size in bytes, including this header.
  #[inline]
  pub const fn byte_len(self) -> u32 {
    ((self.word & LEN_MASK) >> LEN_SHIFT) as u32
  }

  /// Decodes the byte length of a raw normal word without constructing a header.
  #[inline]
  pub const fn byte_len_of(word: u64) -> u32 {
    ((word & LEN_MASK) >> LEN_SHIFT) as u32
  }

  /// Overwrites the total allocation size.
  #[inline]
  pub fn set_byte_len(&mut self, byte_len: u32) {
    debug_assert!(byte_len as usize & 7 == 0);
    self.word = (self.word & !LEN_MASK) | ((byte_len as u64) << LEN_SHIFT);
  }

  /// Sixteen-bit subclass flag area stored in bits `[63:48]`.
  #[inline]
  pub const fn flag(self) -> u16 {
    ((self.word & FLAG_MASK) >> FLAG_SHIFT) as u16
  }

  /// Overwrites the subclass flag area.
  #[inline]
  pub fn set_flag(&mut self, flag: u16) {
    self.word = (self.word & !FLAG_MASK) | ((flag as u64) << FLAG_SHIFT);
  }
}

impl Debug for GcHeader {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    if self.is_forwarded() {
      f.debug_struct("GcHeader")
        .field("forwarded", &self.forwarding_addr())
        .finish()
    } else {
      f.debug_struct("GcHeader")
        .field("color", &self.color())
        .field("kind", &self.kind())
        .field("byte_len", &self.byte_len())
        .field("flag", &self.flag())
        .finish()
    }
  }
}

/// Rounds `size` up to the eight-byte cell alignment.
#[inline]
pub const fn align8(size: usize) -> usize {
  size.saturating_add(7) & !7
}

/// Total aligned size of a cell with `payload_len` bytes after the header.
#[inline]
pub const fn total_size(payload_len: usize) -> usize {
  align8(HEADER_SIZE.saturating_add(payload_len))
}

const _: () = assert!(size_of::<GcHeader>() == 8);
const _: () = assert!(align_of::<GcHeader>() == 8);
const _: () = assert!(CellKind::Unset as usize == 0);
const _: () = assert!((CellKind::WasmItem as usize) < CELL_KIND_CAP);
