//! Interned atoms for property keys and string literals.
//!
//! [`AtomId`] is a 32-bit handle split into three disjoint regions:
//!
//! - bit 31 set: an inline array index in `0..=0x7FFF_FFFF`;
//! - bit 31 clear and `id < PREDEFINED_COUNT`: a compile-time fixed atom from
//!   [`crate::predefined`];
//! - bit 31 clear and `id >= PREDEFINED_COUNT`: a runtime [`AtomTable`] slot.
//!
//! The split covers the complete ECMA-262 array index range without
//! collisions: low indices are encoded directly into the id, while
//! `2147483648..=4294967294` are interned and flagged in their entry. Latin1
//! and UTF-16 payloads live in separate buffers, so a view never needs an
//! unaligned reinterpretation.

use core::{
  char::{REPLACEMENT_CHARACTER, decode_utf16},
  fmt::{self, Formatter, Write},
  mem::{size_of, take},
  str,
};

use ihash::hash32;

use crate::predefined::{PREDEFINED_COUNT, kind_of, name_of, string_atom};

/// Bit that marks an inline array index.
const INLINE_INDEX_BIT: u32 = 0x8000_0000;
/// Largest array index encoded directly into an [`AtomId`] (`2^31 - 1`).
pub const MAX_INLINE_INDEX: u32 = 0x7FFF_FFFF;
/// Largest ECMA-262 array index (`2^32 - 2`).
pub const MAX_ARRAY_INDEX: u32 = u32::MAX - 1;

/// Entry payload lives in `utf16_buf` instead of `latin1_buf`.
const F_UTF16: u8 = 1 << 0;
/// Entry represents an array index in `2^31..=2^32 - 2`.
const F_HIGH_ARRAY_INDEX: u8 = 1 << 1;
/// Entry was reached during the current mark phase.
const F_MARKED: u8 = 1 << 2;
/// Entry was reclaimed; its slot waits on the free list.
const F_DEAD: u8 = 1 << 3;

/// Smallest power-of-two capacity of the slot index.
const MIN_INDEX_CAP: usize = 16;
/// Largest code unit that is also representable in Latin1.
const MAX_LATIN1_UNIT: u16 = 0xFF;
/// Number of usable table slots; ids above it would collide with bit 31.
const MAX_TABLE_SLOT_COUNT: u32 = MAX_INLINE_INDEX - PREDEFINED_COUNT + 1;

const _: () = assert!(PREDEFINED_COUNT <= MAX_INLINE_INDEX);

/// Handle to an interned atom.
///
/// `AtomId` is small enough to be copied and compared as a plain integer, so
/// property lookup never touches atom memory. Use [`AtomTable::atom_str`] to
/// recover the text of an interned atom; inline array indices have no stored
/// text and return `None` there.
///
/// An id obtained from a collected atom is invalid: [`AtomTable::sweep_unmarked`]
/// may later hand the same slot to a different atom.
#[repr(transparent)]
#[derive(Copy, Clone, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct AtomId(u32);

impl AtomId {
  /// Encodes an array index in `0..=0x7FFF_FFFF` without allocation or lookup.
  #[inline]
  pub const fn try_from_inline_index(index: u32) -> Option<Self> {
    if index <= MAX_INLINE_INDEX {
      Some(Self(INLINE_INDEX_BIT | index))
    } else {
      None
    }
  }

  /// Returns the inline array index, if this id encodes one.
  #[inline]
  pub const fn as_inline_index(self) -> Option<u32> {
    if self.0 & INLINE_INDEX_BIT != 0 {
      Some(self.0 & MAX_INLINE_INDEX)
    } else {
      None
    }
  }

  /// Rebuilds an id from its 32-bit representation.
  ///
  /// Every `u32` maps to exactly one region of the id space. Table ids are
  /// only meaningful for the [`AtomTable`] that produced them.
  #[inline]
  pub const fn from_bits(bits: u32) -> Self {
    Self(bits)
  }

  /// Returns the 32-bit representation, for snapshots and bytecode.
  #[inline]
  pub const fn to_bits(self) -> u32 {
    self.0
  }

  /// Wraps a compile-time fixed id.
  #[inline]
  pub(crate) const fn from_predefined(index: u32) -> Self {
    debug_assert!(index < PREDEFINED_COUNT);
    Self(index)
  }

  /// Returns the runtime table slot, or `None` for inline and fixed ids.
  #[inline]
  pub(crate) const fn as_table_slot(self) -> Option<u32> {
    if self.0 & INLINE_INDEX_BIT != 0 || self.0 < PREDEFINED_COUNT {
      None
    } else {
      Some(self.0 - PREDEFINED_COUNT)
    }
  }

  /// Wraps a runtime table slot.
  #[inline]
  const fn from_slot(slot: u32) -> Self {
    Self(PREDEFINED_COUNT + slot)
  }
}

/// Namespace of an interned atom.
///
/// Symbols and `#private` names are kept apart from ordinary strings even
/// when their text matches, mirroring the separate property-key namespaces of
/// the language.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum AtomKind {
  /// A regular interned string or a canonical array index.
  String = 0,
  /// A well-known symbol, or a runtime symbol with its own identity.
  Symbol = 1,
  /// A `#private` class field name.
  Private = 2,
}

/// Zero-copy view of interned text.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum AtomStr<'a> {
  /// Latin1 bytes; each byte denotes the code point `U+0000..=U+00FF`.
  Latin1(&'a [u8]),
  /// UTF-16 code units.
  Utf16(&'a [u16]),
}

impl fmt::Display for AtomStr<'_> {
  fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
    match self {
      Self::Latin1(byte_li) => {
        for &byte in *byte_li {
          f.write_char(char::from(byte))?;
        }
        Ok(())
      }
      Self::Utf16(unit_li) => {
        for decoded in decode_utf16(unit_li.iter().copied()) {
          f.write_char(decoded.unwrap_or(REPLACEMENT_CHARACTER))?;
        }
        Ok(())
      }
    }
  }
}

/// One table slot.
///
/// The layout is exactly 16 bytes. `hash` stores the content hash for strings
/// (the only indexed kind), the numeric value for high array indices, and zero
/// for unique atoms that are never probed.
#[derive(Copy, Clone)]
struct AtomEntry {
  offset: u32,
  len: u32,
  hash: u32,
  kind: AtomKind,
  flag: u8,
}

const _: () = assert!(size_of::<AtomEntry>() == 16);
const _: () = assert!(size_of::<AtomId>() == size_of::<u32>());

/// Whether a slot can be reclaimed by [`AtomTable::sweep_unmarked`].
#[inline]
const fn is_collectible(kind: AtomKind) -> bool {
  matches!(kind, AtomKind::Symbol | AtomKind::Private)
}

/// Whether a kind participates in the deduplication index.
#[inline]
const fn is_indexed(kind: AtomKind) -> bool {
  matches!(kind, AtomKind::String)
}

/// Returns the probe capacity that keeps the load factor at or below one half.
#[inline]
fn index_capacity(len: usize) -> usize {
  (len * 2).max(MIN_INDEX_CAP).next_power_of_two()
}

/// Runtime intern table for property names, symbols and private names.
///
/// Interning an array index string such as `"123"` yields the same id as
/// [`AtomId::try_from_inline_index`], so property access by index and by the
/// equivalent string always agree. Indices above `0x7FFF_FFFF` are interned
/// and flagged instead of being folded into bit 31.
///
/// Strings are immortal and deduplicated by content. Symbols and private names
/// are unique per call and reclaimed by [`AtomTable::sweep_unmarked`], which
/// keeps every live slot in place: ids of live atoms never change, and the
/// slots of collected atoms are reused by later interning.
///
/// Interning aborts when the 4 GiB payload or the slot space is exhausted.
pub struct AtomTable {
  latin1_buf: Vec<u8>,
  utf16_buf: Vec<u16>,
  /// Dense slot array; reclaimed slots stay as tombstones until reused.
  entry_li: Vec<AtomEntry>,
  /// Reclaimed slots available for reuse.
  free_li: Vec<u32>,
  /// Open-addressed index over indexed slots (`slot + 1`, zero is empty).
  index: Vec<u32>,
  /// Number of indexed (string) slots, which never die.
  indexed_count: usize,
  /// Number of live slots, excluding tombstones.
  live_count: usize,
  /// Bytes of `latin1_buf` that no live entry references.
  dead_latin1: usize,
  /// Code units of `utf16_buf` that no live entry references.
  dead_utf16: usize,
  scratch: Vec<u8>,
}

impl AtomTable {
  /// Creates an empty table.
  #[must_use]
  pub const fn new() -> Self {
    Self {
      latin1_buf: Vec::new(),
      utf16_buf: Vec::new(),
      entry_li: Vec::new(),
      free_li: Vec::new(),
      index: Vec::new(),
      indexed_count: 0,
      live_count: 0,
      dead_latin1: 0,
      dead_utf16: 0,
      scratch: Vec::new(),
    }
  }

  /// Interns a Latin1 string.
  ///
  /// Canonical array index strings are reduced to [`AtomId::try_from_inline_index`]
  /// or to the single flagged entry for their value. Builtin names return the
  /// compile-time fixed id.
  pub fn intern_latin1(&mut self, byte_li: &[u8]) -> AtomId {
    if let Some(value) = canonical_array_index(byte_li) {
      if let Some(id) = AtomId::try_from_inline_index(value) {
        return id;
      }
      return self.intern_string(AtomStr::Latin1(byte_li), value, F_HIGH_ARRAY_INDEX);
    }
    if let Some(id) = fixed_latin1(byte_li) {
      return id;
    }
    let hash = hash32(byte_li);
    self.intern_string(AtomStr::Latin1(byte_li), hash, 0)
  }

  /// Interns a UTF-16 string.
  ///
  /// Every code unit `<= 0xFF` is narrowed into the Latin1 buffer so both
  /// encodings of the same text share one [`AtomId`].
  pub fn intern_utf16(&mut self, unit_li: &[u16]) -> AtomId {
    let mut scratch = take(&mut self.scratch);
    scratch.clear();
    scratch.reserve(unit_li.len());
    let mut is_wide = false;
    for &unit in unit_li {
      if unit > MAX_LATIN1_UNIT {
        is_wide = true;
        break;
      }
      scratch.push(unit as u8);
    }
    if !is_wide {
      let id = self.intern_latin1(&scratch);
      self.scratch = scratch;
      return id;
    }
    self.scratch = scratch;
    let hash = self.hash_utf16(unit_li);
    self.intern_string(AtomStr::Utf16(unit_li), hash, 0)
  }

  /// Interns a symbol description.
  ///
  /// Every call produces a distinct id, even for equal descriptions: runtime
  /// symbols compare by identity. Well-known symbols are fixed atoms and are
  /// looked up through [`crate::predefined::well_known_symbol`] instead.
  pub fn intern_symbol(&mut self, description: &str) -> AtomId {
    self.insert_text(AtomKind::Symbol, description)
  }

  /// Interns one `#private` declaration name.
  ///
  /// Every call produces a distinct id, so two classes that both declare `#x`
  /// receive different brands. The compiler should intern each declaration
  /// once and reuse that id for all uses inside the class. Private names never
  /// collide with a string or symbol of the same text.
  pub fn intern_private(&mut self, name: &str) -> AtomId {
    self.insert_text(AtomKind::Private, name)
  }

  /// Returns the array index denoted by `id`, if it denotes one.
  ///
  /// Inline indices are answered by a bit test. Interned high indices need one
  /// flag test and a field read; other atoms fall through to `None`.
  #[inline]
  pub fn as_array_index(&self, id: AtomId) -> Option<u32> {
    if let Some(index) = id.as_inline_index() {
      return Some(index);
    }
    let entry = *self.entry_li.get(id.as_table_slot()? as usize)?;
    if entry.flag & (F_DEAD | F_HIGH_ARRAY_INDEX) != F_HIGH_ARRAY_INDEX {
      return None;
    }
    Some(entry.hash)
  }

  /// Returns the text of `id`, or `None` for inline indices and dead slots.
  pub fn atom_str(&self, id: AtomId) -> Option<AtomStr<'_>> {
    if id.as_inline_index().is_some() {
      return None;
    }
    if let Some(text) = name_of(id) {
      return Some(AtomStr::Latin1(text.as_bytes()));
    }
    let slot = id.as_table_slot()?;
    let entry = *self.entry_li.get(slot as usize)?;
    if entry.flag & F_DEAD != 0 {
      return None;
    }
    Some(self.entry_str(&entry))
  }

  /// Returns the namespace of `id`.
  ///
  /// Inline array indices are string keys. Fixed and runtime atoms report the
  /// namespace they were interned under.
  pub fn atom_kind(&self, id: AtomId) -> Option<AtomKind> {
    if id.as_inline_index().is_some() {
      return Some(AtomKind::String);
    }
    if let Some(kind) = kind_of(id) {
      return Some(kind);
    }
    let entry = *self.entry_li.get(id.as_table_slot()? as usize)?;
    if entry.flag & F_DEAD != 0 {
      return None;
    }
    Some(entry.kind)
  }

  /// Marks a collectible atom as reachable for the next sweep.
  ///
  /// Strings and high array indices are immortal and ignore the mark.
  pub fn mark_atom(&mut self, id: AtomId) {
    let Some(slot) = id.as_table_slot() else {
      return;
    };
    let Some(entry) = self.entry_li.get_mut(slot as usize) else {
      return;
    };
    if entry.flag & F_DEAD == 0 && is_collectible(entry.kind) {
      entry.flag |= F_MARKED;
    }
  }

  /// Drops every unmarked symbol and private name.
  ///
  /// Live slots are never moved, so their ids stay valid. Reclaimed slots are
  /// queued for reuse. Returns the number of reclaimed slots. Buffers are
  /// compacted when dead bytes outnumber live bytes, bounding long-lived
  /// table fragmentation.
  pub fn sweep_unmarked(&mut self) -> usize {
    let mut freed_latin1 = 0usize;
    let mut freed_utf16 = 0usize;
    let mut dead = 0usize;
    for (slot, entry) in self.entry_li.iter_mut().enumerate() {
      if entry.flag & F_DEAD != 0 {
        continue;
      }
      if is_collectible(entry.kind) && entry.flag & F_MARKED == 0 {
        entry.flag = (entry.flag & !F_MARKED) | F_DEAD;
        self.free_li.push(slot as u32);
        if entry.flag & F_UTF16 == 0 {
          freed_latin1 += entry.len as usize;
        } else {
          freed_utf16 += entry.len as usize;
        }
        dead += 1;
      }
    }
    if dead != 0 {
      self.live_count -= dead;
      self.dead_latin1 += freed_latin1;
      self.dead_utf16 += freed_utf16;
      self.compact_if_needed();
    }
    for entry in &mut self.entry_li {
      entry.flag &= !F_MARKED;
    }
    dead
  }

  /// Number of live runtime slots, excluding reclaimed tombstones.
  #[must_use]
  pub fn atom_count(&self) -> usize {
    self.live_count
  }

  /// Bytes retained by the payload buffers.
  #[must_use]
  pub fn buffer_byte_len(&self) -> usize {
    self.latin1_buf.len() + self.utf16_buf.len() * size_of::<u16>()
  }

  /// Hashes UTF-16 units as little-endian bytes through a reusable buffer.
  fn hash_utf16(&mut self, unit_li: &[u16]) -> u32 {
    let mut scratch = take(&mut self.scratch);
    scratch.clear();
    scratch.extend(unit_li.iter().flat_map(|unit| unit.to_le_bytes()));
    let hash = hash32(&scratch);
    self.scratch = scratch;
    hash
  }

  /// Inserts a unique symbol-like atom without hashing or probing.
  fn insert_text(&mut self, kind: AtomKind, text: &str) -> AtomId {
    if text.is_ascii() {
      self.insert(kind, AtomStr::Latin1(text.as_bytes()), 0, 0)
    } else {
      let unit_li: Vec<u16> = text.encode_utf16().collect();
      self.insert(kind, AtomStr::Utf16(&unit_li), 0, 0)
    }
  }

  /// Deduplicates and inserts a string atom.
  fn intern_string(&mut self, view: AtomStr<'_>, hash: u32, flag: u8) -> AtomId {
    if let Some(slot) = self.find(hash, view) {
      return AtomId::from_slot(slot);
    }
    self.insert(AtomKind::String, view, hash, flag)
  }

  /// Appends or recycles a slot, growing the probe index when needed.
  fn insert(&mut self, kind: AtomKind, view: AtomStr<'_>, hash: u32, flag: u8) -> AtomId {
    if is_indexed(kind) {
      self.reserve_index(self.indexed_count + 1);
    }
    let (offset, len, is_utf16) = match view {
      AtomStr::Latin1(byte_li) => {
        let offset = u32::try_from(self.latin1_buf.len()).expect("atom buffer exceeds 4 GiB");
        let len = u32::try_from(byte_li.len()).expect("atom text exceeds 4 GiB");
        self.latin1_buf.extend_from_slice(byte_li);
        (offset, len, false)
      }
      AtomStr::Utf16(unit_li) => {
        let offset = u32::try_from(self.utf16_buf.len()).expect("atom buffer exceeds 4 GiB");
        let len = u32::try_from(unit_li.len()).expect("atom text exceeds 4 GiB");
        self.utf16_buf.extend_from_slice(unit_li);
        (offset, len, true)
      }
    };
    let entry = AtomEntry {
      offset,
      len,
      hash,
      kind,
      flag: flag | if is_utf16 { F_UTF16 } else { 0 },
    };
    let slot = match self.free_li.pop() {
      Some(slot) => {
        self.entry_li[slot as usize] = entry;
        slot
      }
      None => {
        let slot = u32::try_from(self.entry_li.len()).expect("atom table exceeds 4 GiB slots");
        assert!(
          slot < MAX_TABLE_SLOT_COUNT,
          "atom table slot space exhausted"
        );
        self.entry_li.push(entry);
        slot
      }
    };
    self.live_count += 1;
    if is_indexed(kind) {
      self.index_insert(slot, hash);
      self.indexed_count += 1;
    }
    AtomId::from_slot(slot)
  }

  /// Probes for an indexed string with equal hash and content.
  fn find(&self, hash: u32, view: AtomStr<'_>) -> Option<u32> {
    if self.index.is_empty() {
      return None;
    }
    let mask = self.index.len() - 1;
    let mut probe = hash as usize & mask;
    loop {
      let encoded = self.index[probe];
      if encoded == 0 {
        return None;
      }
      let slot = encoded - 1;
      if self.entry_match(slot, hash, view) {
        return Some(slot);
      }
      probe = (probe + 1) & mask;
    }
  }

  /// Compares one indexed entry against a candidate atom.
  #[inline]
  fn entry_match(&self, slot: u32, hash: u32, view: AtomStr<'_>) -> bool {
    let entry = self.entry_li[slot as usize];
    entry.hash == hash && self.entry_str(&entry) == view
  }

  /// Resolves the text view of an entry.
  #[inline]
  fn entry_str<'a>(&'a self, entry: &AtomEntry) -> AtomStr<'a> {
    let start = entry.offset as usize;
    let end = start + entry.len as usize;
    if entry.flag & F_UTF16 == 0 {
      AtomStr::Latin1(&self.latin1_buf[start..end])
    } else {
      AtomStr::Utf16(&self.utf16_buf[start..end])
    }
  }

  /// Grows the probe index if the next string would exceed half load.
  fn reserve_index(&mut self, next_len: usize) {
    let capacity = index_capacity(next_len);
    if capacity > self.index.len() {
      self.rebuild_index(capacity);
    }
  }

  /// Rebuilds the probe index at `capacity` entries.
  fn rebuild_index(&mut self, capacity: usize) {
    self.index.clear();
    self.index.resize(capacity, 0);
    let mask = capacity - 1;
    for slot in 0..self.entry_li.len() {
      let entry = self.entry_li[slot];
      if entry.flag & F_DEAD != 0 || !is_indexed(entry.kind) {
        continue;
      }
      let mut probe = entry.hash as usize & mask;
      while self.index[probe] != 0 {
        probe = (probe + 1) & mask;
      }
      self.index[probe] = slot as u32 + 1;
    }
  }

  /// Inserts a slot into an index that already has room.
  #[inline]
  fn index_insert(&mut self, slot: u32, hash: u32) {
    let mask = self.index.len() - 1;
    let mut probe = hash as usize & mask;
    while self.index[probe] != 0 {
      probe = (probe + 1) & mask;
    }
    self.index[probe] = slot + 1;
  }

  /// Compacts payload buffers whose dead bytes outnumber live bytes.
  fn compact_if_needed(&mut self) {
    let live_latin1 = self.latin1_buf.len() - self.dead_latin1;
    if self.dead_latin1 > live_latin1 {
      self.compact_latin1();
      self.dead_latin1 = 0;
    }
    let live_utf16 = self.utf16_buf.len() - self.dead_utf16;
    if self.dead_utf16 > live_utf16 {
      self.compact_utf16();
      self.dead_utf16 = 0;
    }
  }

  /// Moves live Latin1 payloads together and rewrites their offsets.
  fn compact_latin1(&mut self) {
    let mut buf = Vec::with_capacity(self.latin1_buf.len() - self.dead_latin1);
    for entry in &mut self.entry_li {
      if entry.flag & (F_DEAD | F_UTF16) != 0 {
        continue;
      }
      let start = entry.offset as usize;
      let end = start + entry.len as usize;
      entry.offset = buf.len() as u32;
      buf.extend_from_slice(&self.latin1_buf[start..end]);
    }
    self.latin1_buf = buf;
  }

  /// Moves live UTF-16 payloads together and rewrites their offsets.
  fn compact_utf16(&mut self) {
    let mut buf = Vec::with_capacity(self.utf16_buf.len() - self.dead_utf16);
    for entry in &mut self.entry_li {
      if entry.flag & F_DEAD != 0 || entry.flag & F_UTF16 == 0 {
        continue;
      }
      let start = entry.offset as usize;
      let end = start + entry.len as usize;
      entry.offset = buf.len() as u32;
      buf.extend_from_slice(&self.utf16_buf[start..end]);
    }
    self.utf16_buf = buf;
  }
}

impl Default for AtomTable {
  fn default() -> Self {
    Self::new()
  }
}

/// Looks up a builtin name among the compile-time fixed string atoms.
#[inline]
fn fixed_latin1(byte_li: &[u8]) -> Option<AtomId> {
  str::from_utf8(byte_li).ok().and_then(string_atom)
}

/// Parses a canonical array index string.
///
/// Accepts `0` or a digit sequence without a leading zero whose value is at
/// most [`MAX_ARRAY_INDEX`]. Rejects signs, fractions, whitespace, overflow
/// and `4294967295`.
fn canonical_array_index(byte_li: &[u8]) -> Option<u32> {
  let &first = byte_li.first()?;
  if !first.is_ascii_digit() {
    return None;
  }
  if first == b'0' && byte_li.len() > 1 {
    return None;
  }
  let mut value = 0u32;
  for &byte in byte_li {
    let digit = byte.wrapping_sub(b'0');
    if digit > 9 {
      return None;
    }
    value = value.checked_mul(10)?.checked_add(u32::from(digit))?;
  }
  (value <= MAX_ARRAY_INDEX).then_some(value)
}
