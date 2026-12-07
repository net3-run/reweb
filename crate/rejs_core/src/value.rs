//! 64-bit NaN-boxed value representation.
//!
//! Every `f64` bit pattern below `0xFFF8_0000_0000_0000` is a number. All
//! non-`f64` payloads live in the negative quiet-NaN space `0xFFF8..=0xFFFF`,
//! so [`Value::is_f64`] is a single unsigned comparison and pointers never
//! collide with the x86_64 default NaN (`0xFFF8_0000_0000_0000`), which is
//! reserved as a poison value.
//!
//! Heap references are stored as 48-bit addresses without a type tag inside
//! [`Value`]; the tag in the high 16 bits selects the concrete GC cell. Only
//! [`HeapTag`] is exposed so `rejs_gc` can map its own pointer types onto the
//! encoding.

use core::ptr::with_exposed_provenance_mut;

/// Canonical positive quiet NaN. Every NaN entering the engine is rewritten
/// to this bit pattern so that `Value` never carries a negative NaN.
pub const CANONICAL_NAN: u64 = 0x7FF8_0000_0000_0000;

const TAG_SHIFT: u32 = 48;
const PAYLOAD_MASK: u64 = 0x0000_FFFF_FFFF_FFFF;
const TAG_MASK: u64 = !PAYLOAD_MASK;

/// Heap addresses must fit the 48-bit payload and be 8-byte aligned.
const POINTER_MASK: u64 = 0x0000_FFFF_FFFF_FFF8;

/// Bits removed when a 48-bit `SmallBigInt` payload is sign-extended.
const SMALL_BIGINT_SHIFT: u32 = 64 - TAG_SHIFT;

/// High byte shared by every heap tag; the `0xFC..=0xFF` byte below it
/// selects the concrete cell kind.
const HEAP_TAG_BASE: u64 = 0xFF00_0000_0000_0000;

/// Heap cell kind carried by the low byte of a pointer [`Value`]'s 16-bit tag.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum HeapTag {
  /// `GcPtr<JsStr>`.
  Str = 0xFC,
  /// `GcPtr<JsObj>`.
  Obj = 0xFD,
  /// `GcPtr<JsBigInt>`.
  HeapBigInt = 0xFE,
  /// Internal GC cell (`JsEnv`, `Upvalue`, `PropStore`, `Promise`, ...).
  Cell = 0xFF,
}

impl HeapTag {
  const fn bits(self) -> u64 {
    HEAP_TAG_BASE | ((self as u64) << TAG_SHIFT)
  }
}

const TAG_IMM: u64 = 0xFFF8_0000_0000_0000;
const TAG_I32: u64 = 0xFFF9_0000_0000_0000;
const TAG_SYMBOL: u64 = 0xFFFA_0000_0000_0000;
const TAG_SMALL_BIGINT: u64 = 0xFFFB_0000_0000_0000;
const TAG_STR: u64 = HeapTag::Str.bits();
const TAG_OBJ: u64 = HeapTag::Obj.bits();
const TAG_HEAP_BIGINT: u64 = HeapTag::HeapBigInt.bits();
const TAG_CELL: u64 = HeapTag::Cell.bits();

const IMM_EMPTY: u64 = 1;
const IMM_NULL: u64 = 2;
const IMM_UNDEFINED: u64 = 3;
const IMM_FALSE: u64 = 4;
const IMM_TRUE: u64 = 5;
const IMM_EXCEPTION: u64 = 6;

/// Unnormalized NaN bit pattern produced by x86_64 hardware. Payload zero is
/// never a legal immediate; seeing it means a numeric entry skipped
/// [`Value::canonicalize_f64`]. Raw bit writers (JIT, snapshots) must
/// canonicalize before storing a number.
const POISON: u64 = TAG_IMM;

/// A JavaScript value stored in one machine word.
///
/// `Value` deliberately does not implement `PartialEq`/`Eq`: raw bit equality
/// is wrong across the `I32`/`f64` representations and for `NaN`. Use
/// [`Value::bits_eq`] for representation identity or one of
/// [`Value::same_value`], [`Value::same_value_zero`] and
/// [`Value::strict_eq_primitive`] for ECMAScript semantics.
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct Value(u64);

impl Value {
  /// Absent completion value; replaces `Option<Value>` on hot paths.
  pub const EMPTY: Self = Self(TAG_IMM | IMM_EMPTY);
  /// JavaScript `null`.
  pub const NULL: Self = Self(TAG_IMM | IMM_NULL);
  /// JavaScript `undefined`.
  pub const UNDEFINED: Self = Self(TAG_IMM | IMM_UNDEFINED);
  /// JavaScript `false`.
  pub const FALSE: Self = Self(TAG_IMM | IMM_FALSE);
  /// JavaScript `true`.
  pub const TRUE: Self = Self(TAG_IMM | IMM_TRUE);
  /// Marker for a pending exception in VM registers.
  pub const EXCEPTION: Self = Self(TAG_IMM | IMM_EXCEPTION);

  /// Smallest integer stored inline as a `SmallBigInt`.
  pub const SMALL_BIGINT_MIN: i64 = -(1i64 << 47);
  /// Largest integer stored inline as a `SmallBigInt`.
  pub const SMALL_BIGINT_MAX: i64 = (1i64 << 47) - 1;

  // Constructors

  /// Packs a signed 32-bit integer into the `I32` tag.
  #[inline]
  pub const fn from_i32(value: i32) -> Self {
    Self(TAG_I32 | (value as u32 as u64))
  }

  /// Packs a boolean without a branch.
  #[inline]
  pub const fn from_bool(value: bool) -> Self {
    Self(TAG_IMM | IMM_FALSE | (value as u64))
  }

  /// Canonicalizes a floating-point result.
  ///
  /// All NaNs (positive, negative, signaling and the x86_64 default NaN)
  /// collapse to [`CANONICAL_NAN`]; every other bit pattern, including
  /// `+0.0`, `-0.0` and `-Infinity`, is preserved.
  #[inline]
  pub fn canonicalize_f64(value: f64) -> Self {
    if value.is_nan() {
      Self(CANONICAL_NAN)
    } else {
      Self(value.to_bits())
    }
  }

  /// Encodes a number, using the `I32` tag when the value round-trips exactly.
  ///
  /// Comparing bit patterns rejects `-0.0` and all NaNs, which then go through
  /// [`Value::canonicalize_f64`].
  #[inline]
  pub fn from_number(value: f64) -> Self {
    let int = value as i32;
    if (int as f64).to_bits() == value.to_bits() {
      Self::from_i32(int)
    } else {
      Self::canonicalize_f64(value)
    }
  }

  /// Encodes a 48-bit two's-complement `BigInt`.
  ///
  /// # Panics
  ///
  /// Panics in debug builds when `value` is outside
  /// [`Value::SMALL_BIGINT_MIN`]`..=`[`Value::SMALL_BIGINT_MAX`].
  #[inline]
  pub const fn from_small_bigint(value: i64) -> Self {
    debug_assert!(
      value >= Self::SMALL_BIGINT_MIN && value <= Self::SMALL_BIGINT_MAX,
      "small bigint is outside the 48-bit range"
    );
    Self(TAG_SMALL_BIGINT | ((value as u64) & PAYLOAD_MASK))
  }

  /// Packs the atom id of a `Symbol`-kind atom.
  #[inline]
  pub const fn from_symbol(atom_id: u32) -> Self {
    Self(TAG_SYMBOL | (atom_id as u64))
  }

  /// Packs a heap pointer with an explicit [`HeapTag`].
  ///
  /// The address must come from an engine allocation below `2^48` and be
  /// 8-byte aligned. The payload is masked in release builds so a malformed
  /// address can never overwrite the tag.
  ///
  /// # Panics
  ///
  /// Panics in debug builds for null, unaligned or above-48-bit addresses.
  #[inline]
  pub fn from_heap_ptr<T>(ptr: *const T, tag: HeapTag) -> Self {
    let addr = ptr.expose_provenance() as u64;
    debug_assert!(!ptr.is_null(), "heap pointer must not be null");
    debug_assert_eq!(
      addr & !POINTER_MASK,
      0,
      "heap pointer must be 8-byte aligned and fit the 48-bit payload"
    );
    Self(tag.bits() | (addr & PAYLOAD_MASK))
  }

  // Raw access and unchecked decoders

  /// Returns the raw machine word.
  #[inline]
  pub const fn to_bits(self) -> u64 {
    self.0
  }

  /// Reinterprets the bits as an `f64` without checking [`Value::is_f64`].
  #[inline]
  pub const fn as_f64_unchecked(self) -> f64 {
    debug_assert!(self.is_f64(), "as_f64_unchecked on a non-f64 value");
    f64::from_bits(self.0)
  }

  /// Extracts the signed payload of an `I32` without checking the tag.
  #[inline]
  pub const fn as_i32(self) -> i32 {
    debug_assert!(self.is_i32(), "as_i32 on a non-i32 value");
    self.0 as u32 as i32
  }

  /// Converts a numeric value (`I32` or `f64`) to an `f64`.
  #[inline]
  pub fn to_number_f64(self) -> f64 {
    if self.is_f64() {
      f64::from_bits(self.0)
    } else {
      debug_assert!(self.is_i32(), "to_number_f64 on a non-numeric value");
      self.as_i32() as f64
    }
  }

  /// Decodes the 48-bit two's-complement payload of a `SmallBigInt`.
  #[inline]
  pub const fn as_small_bigint(self) -> i64 {
    debug_assert!(
      self.is_small_bigint(),
      "as_small_bigint on a non-small-bigint value"
    );
    ((self.0 as i64) << SMALL_BIGINT_SHIFT) >> SMALL_BIGINT_SHIFT
  }

  /// Returns the atom id stored in a `Symbol`.
  #[inline]
  pub const fn as_symbol(self) -> u32 {
    debug_assert!(self.is_symbol(), "as_symbol on a non-symbol value");
    self.0 as u32
  }

  /// Returns the heap tag of a pointer value.
  #[inline]
  pub const fn heap_tag(self) -> Option<HeapTag> {
    match self.0 & TAG_MASK {
      TAG_STR => Some(HeapTag::Str),
      TAG_OBJ => Some(HeapTag::Obj),
      TAG_HEAP_BIGINT => Some(HeapTag::HeapBigInt),
      TAG_CELL => Some(HeapTag::Cell),
      _ => None,
    }
  }

  /// Decodes a heap pointer with an explicit [`HeapTag`].
  ///
  /// # Safety
  ///
  /// The value must carry `tag`, `T` must be the cell type that `tag` denotes,
  /// and the address must still point to a live engine allocation. The address
  /// must have been exposed through [`Value::from_heap_ptr`]; this encoding
  /// does not support strict-provenance decoding.
  #[inline]
  pub unsafe fn as_heap_ptr<T>(self, tag: HeapTag) -> *mut T {
    debug_assert_eq!(
      self.heap_tag(),
      Some(tag),
      "value does not carry the expected heap tag"
    );
    let addr = (self.0 & PAYLOAD_MASK) as usize;
    with_exposed_provenance_mut::<T>(addr)
  }

  // Predicates

  /// Whether this is an IEEE-754 number. One unsigned comparison.
  #[inline]
  pub const fn is_f64(self) -> bool {
    self.0 < TAG_IMM
  }

  /// Whether this is an inline signed 32-bit integer.
  #[inline]
  pub const fn is_i32(self) -> bool {
    (self.0 & TAG_MASK) == TAG_I32
  }

  /// Whether this is a `Symbol`.
  #[inline]
  pub const fn is_symbol(self) -> bool {
    (self.0 & TAG_MASK) == TAG_SYMBOL
  }

  /// Whether this is an inline `BigInt`.
  #[inline]
  pub const fn is_small_bigint(self) -> bool {
    (self.0 & TAG_MASK) == TAG_SMALL_BIGINT
  }

  /// Whether this is a `GcPtr<JsStr>`.
  #[inline]
  pub const fn is_str(self) -> bool {
    (self.0 & TAG_MASK) == TAG_STR
  }

  /// Whether this is a `GcPtr<JsObj>`.
  #[inline]
  pub const fn is_obj(self) -> bool {
    (self.0 & TAG_MASK) == TAG_OBJ
  }

  /// Whether this is a `GcPtr<JsBigInt>`.
  #[inline]
  pub const fn is_heap_bigint(self) -> bool {
    (self.0 & TAG_MASK) == TAG_HEAP_BIGINT
  }

  /// Whether this is an internal GC cell pointer.
  #[inline]
  pub const fn is_cell(self) -> bool {
    (self.0 & TAG_MASK) == TAG_CELL
  }

  /// Whether this is any GC pointer. One unsigned comparison.
  #[inline]
  pub const fn is_heap_ptr(self) -> bool {
    self.0 >= TAG_STR
  }

  /// Whether this is `null` or `undefined`; one masked comparison.
  #[inline]
  pub const fn is_nullish(self) -> bool {
    (self.0 & !1) == (TAG_IMM | IMM_NULL)
  }

  /// Whether this is `null`.
  #[inline]
  pub const fn is_null(self) -> bool {
    self.0 == (TAG_IMM | IMM_NULL)
  }

  /// Whether this is `undefined`.
  #[inline]
  pub const fn is_undefined(self) -> bool {
    self.0 == (TAG_IMM | IMM_UNDEFINED)
  }

  /// Whether this is the [`Value::EMPTY`] sentinel.
  #[inline]
  pub const fn is_empty(self) -> bool {
    self.0 == (TAG_IMM | IMM_EMPTY)
  }

  /// Whether this is the [`Value::EXCEPTION`] marker.
  #[inline]
  pub const fn is_exception(self) -> bool {
    self.0 == (TAG_IMM | IMM_EXCEPTION)
  }

  /// Whether this is `true` or `false`.
  #[inline]
  pub const fn is_boolean(self) -> bool {
    (self.0 & !1) == (TAG_IMM | IMM_FALSE)
  }

  /// Whether this is an `I32` or `f64`.
  #[inline]
  pub const fn is_number(self) -> bool {
    self.is_f64() || self.is_i32()
  }

  /// Whether this is an inline or heap-allocated `BigInt`.
  #[inline]
  pub const fn is_bigint(self) -> bool {
    self.is_small_bigint() || self.is_heap_bigint()
  }

  /// Whether this is the unnormalized NaN poison value.
  #[inline]
  pub const fn is_poison(self) -> bool {
    self.0 == POISON
  }

  // Equality

  /// Raw bit equality; representation identity, not JavaScript equality.
  #[inline]
  pub const fn bits_eq(self, other: Self) -> bool {
    self.0 == other.0
  }

  /// ECMAScript `SameValue` over the representation stored inline.
  ///
  /// Numbers are compared numerically, so `I32(42)` equals `F64(42.0)`, `NaN`
  /// equals itself and `+0` differs from `-0`. Symbols and internal cells
  /// compare by identity. **Strings and heap bigints compare by pointer at
  /// this layer**: content equality for distinct cells lives in `rejs_object`,
  /// and the VM must resolve those kinds before relying on this method.
  #[inline]
  pub fn same_value(self, other: Self) -> bool {
    if self.is_number() && other.is_number() {
      let left = self.to_number_f64();
      let right = other.to_number_f64();
      if left.is_nan() || right.is_nan() {
        return left.is_nan() && right.is_nan();
      }
      if left == 0.0 && right == 0.0 {
        return left.to_bits() == right.to_bits();
      }
      left == right
    } else {
      self.bits_eq(other)
    }
  }

  /// ECMAScript `SameValueZero`: like [`Value::same_value`] but `+0` equals
  /// `-0`. The same heap-string and heap-bigint caveat applies.
  #[inline]
  pub fn same_value_zero(self, other: Self) -> bool {
    if self.is_number() && other.is_number() {
      let left = self.to_number_f64();
      let right = other.to_number_f64();
      left == right || (left.is_nan() && right.is_nan())
    } else {
      self.bits_eq(other)
    }
  }

  /// ECMAScript strict equality for values stored inline.
  ///
  /// The same heap-string and heap-bigint caveat as [`Value::same_value`]
  /// applies.
  #[inline]
  pub fn strict_eq_primitive(self, other: Self) -> bool {
    if self.is_number() && other.is_number() {
      self.to_number_f64() == other.to_number_f64()
    } else {
      self.bits_eq(other)
    }
  }

  /// ECMAScript `ToBoolean` for values whose truthiness is encoded in the bits.
  ///
  /// `undefined`, `null`, `false`, `±0`, `NaN`, `I32(0)` and
  /// `SmallBigInt(0)` are falsy; symbols, objects, heap bigints and internal
  /// cells are truthy. **Strings always report `true`** because emptiness is
  /// stored in the GC cell; the VM must check `JsStr::len() != 0` before
  /// calling this for a `Str` value.
  #[inline]
  pub fn to_boolean(self) -> bool {
    if self.is_f64() {
      let value = f64::from_bits(self.0);
      return value != 0.0 && !value.is_nan();
    }
    if self.is_i32() {
      return self.0 as u32 != 0;
    }
    if self.is_small_bigint() {
      return self.as_small_bigint() != 0;
    }
    debug_assert!(!self.is_poison(), "unnormalized NaN reached ToBoolean");
    if self.is_poison() {
      return false;
    }
    if self.is_boolean() {
      return self.0 == (TAG_IMM | IMM_TRUE);
    }
    if self.is_nullish() || self.is_empty() || self.is_exception() {
      return false;
    }
    true
  }
}
