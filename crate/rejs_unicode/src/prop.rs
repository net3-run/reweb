//! Unicode general categories, binary properties, scripts and string sets.
//!
//! Lookups index the generated `ucd` tables directly.  Those indices come from
//! the trusted generator output and are never re-validated here; see the
//! crate-level trust-boundary note in [`crate`].

use crate::{
  prop_name::BINARY_PROPERTY_COUNT as GENERATED_BINARY_PROPERTY_COUNT,
  table::{
    self, MAX_CODE_POINT, SCX_DATA, SCX_LEN, SCX_OFF, STRING_PROP_META, STRING_PROP_RANGE,
    STRING_PROP_SEQ,
  },
};
/// One of the 30 specific Unicode general categories or a category group.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum GeneralCategory {
  Other = 0,
  Control = 1,
  Format = 2,
  Unassigned = 3,
  PrivateUse = 4,
  Surrogate = 5,
  Letter = 6,
  CasedLetter = 7,
  LowercaseLetter = 8,
  ModifierLetter = 9,
  OtherLetter = 10,
  TitlecaseLetter = 11,
  UppercaseLetter = 12,
  Mark = 13,
  SpacingMark = 14,
  EnclosingMark = 15,
  NonspacingMark = 16,
  Number = 17,
  DecimalNumber = 18,
  LetterNumber = 19,
  OtherNumber = 20,
  Punctuation = 21,
  ConnectorPunctuation = 22,
  DashPunctuation = 23,
  ClosePunctuation = 24,
  FinalPunctuation = 25,
  InitialPunctuation = 26,
  OtherPunctuation = 27,
  OpenPunctuation = 28,
  Symbol = 29,
  CurrencySymbol = 30,
  ModifierSymbol = 31,
  MathSymbol = 32,
  OtherSymbol = 33,
  Separator = 34,
  LineSeparator = 35,
  ParagraphSeparator = 36,
  SpaceSeparator = 37,
}

const GC_BY_INDEX: [GeneralCategory; 38] = [
  GeneralCategory::Other,
  GeneralCategory::Control,
  GeneralCategory::Format,
  GeneralCategory::Unassigned,
  GeneralCategory::PrivateUse,
  GeneralCategory::Surrogate,
  GeneralCategory::Letter,
  GeneralCategory::CasedLetter,
  GeneralCategory::LowercaseLetter,
  GeneralCategory::ModifierLetter,
  GeneralCategory::OtherLetter,
  GeneralCategory::TitlecaseLetter,
  GeneralCategory::UppercaseLetter,
  GeneralCategory::Mark,
  GeneralCategory::SpacingMark,
  GeneralCategory::EnclosingMark,
  GeneralCategory::NonspacingMark,
  GeneralCategory::Number,
  GeneralCategory::DecimalNumber,
  GeneralCategory::LetterNumber,
  GeneralCategory::OtherNumber,
  GeneralCategory::Punctuation,
  GeneralCategory::ConnectorPunctuation,
  GeneralCategory::DashPunctuation,
  GeneralCategory::ClosePunctuation,
  GeneralCategory::FinalPunctuation,
  GeneralCategory::InitialPunctuation,
  GeneralCategory::OtherPunctuation,
  GeneralCategory::OpenPunctuation,
  GeneralCategory::Symbol,
  GeneralCategory::CurrencySymbol,
  GeneralCategory::ModifierSymbol,
  GeneralCategory::MathSymbol,
  GeneralCategory::OtherSymbol,
  GeneralCategory::Separator,
  GeneralCategory::LineSeparator,
  GeneralCategory::ParagraphSeparator,
  GeneralCategory::SpaceSeparator,
];

// The binary-property enum and its variant count share one list, so the count
// below tracks additions instead of drifting from the enum.
macro_rules! binary_property {
  ($($variant:ident = $value:literal),+ $(,)?) => {
    /// The binary Unicode properties accepted by ECMA-262 `\p{...}`.
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    #[repr(u8)]
    pub enum BinaryProperty {
      $($variant = $value),+
    }

    impl BinaryProperty {
      /// Number of enum variants.
      const COUNT: u64 = [$($value as u64),+].len() as u64;

      /// Largest discriminant; contiguous enum values make this `COUNT - 1`.
      const MAX: u64 = {
        let value_li = [$($value as u64),+];
        let mut max = 0;
        let mut index = 0;
        while index < value_li.len() {
          if value_li[index] > max {
            max = value_li[index];
          }
          index += 1;
        }
        max
      };
    }
  };
}

binary_property! {
  Ascii = 0,
  AsciiHexDigit = 1,
  Alphabetic = 2,
  Any = 3,
  Assigned = 4,
  BidiControl = 5,
  BidiMirrored = 6,
  CaseIgnorable = 7,
  Cased = 8,
  ChangesWhenCasefolded = 9,
  ChangesWhenCasemapped = 10,
  ChangesWhenLowercased = 11,
  ChangesWhenNfkcCasefolded = 12,
  ChangesWhenTitlecased = 13,
  ChangesWhenUppercased = 14,
  Dash = 15,
  DefaultIgnorableCodePoint = 16,
  Deprecated = 17,
  Diacritic = 18,
  Emoji = 19,
  EmojiComponent = 20,
  EmojiModifier = 21,
  EmojiModifierBase = 22,
  EmojiPresentation = 23,
  ExtendedPictographic = 24,
  Extender = 25,
  GraphemeBase = 26,
  GraphemeExtend = 27,
  HexDigit = 28,
  IdsBinaryOperator = 29,
  IdsTrinaryOperator = 30,
  IdContinue = 31,
  IdStart = 32,
  Ideographic = 33,
  JoinControl = 34,
  LogicalOrderException = 35,
  Lowercase = 36,
  Math = 37,
  NoncharacterCodePoint = 38,
  PatternSyntax = 39,
  PatternWhiteSpace = 40,
  QuotationMark = 41,
  Radical = 42,
  RegionalIndicator = 43,
  SentenceTerminal = 44,
  SoftDotted = 45,
  TerminalPunctuation = 46,
  UnifiedIdeograph = 47,
  Uppercase = 48,
  VariationSelector = 49,
  WhiteSpace = 50,
  XidContinue = 51,
  XidStart = 52,
}

/// Number of binary properties, derived from the last variant so adding a
/// property never needs a separate count update.
const BINARY_PROPERTY_COUNT: u64 = BinaryProperty::XidStart as u64 + 1;

// The generator writes its property count into `prop_name.rs`; comparing it
// with the macro-derived count rejects any add or remove on either side.
const _: () = assert!(BinaryProperty::COUNT == BINARY_PROPERTY_COUNT);
const _: () = assert!(BinaryProperty::MAX == BINARY_PROPERTY_COUNT - 1);
const _: () = assert!(BINARY_PROPERTY_COUNT == GENERATED_BINARY_PROPERTY_COUNT as u64);
// The flag table is a `u64` and the ECMAScript whitespace bit follows the last
// binary property, so at most 63 binary properties fit.
const _: () = assert!(BINARY_PROPERTY_COUNT < u64::BITS as u64);

/// ECMAScript `WhiteSpace` bit, stored directly after the binary properties.
const JS_WHITESPACE_BIT: u64 = 1u64 << BINARY_PROPERTY_COUNT;

impl BinaryProperty {
  #[inline(always)]
  const fn bit(self) -> u64 {
    1 << (self as u8)
  }
}

/// ECMAScript `\p{...}` string properties introduced by `/v`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum StringPropertyKind {
  BasicEmoji = 0,
  EmojiKeycapSequence = 1,
  RgiEmojiModifierSequence = 2,
  RgiEmojiFlagSequence = 3,
  RgiEmojiTagSequence = 4,
  RgiEmojiZwjSequence = 5,
  RgiEmoji = 6,
}

/// A Unicode script value.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Script(u16);

impl Script {
  /// The `Unknown` (`Zzzz`) script.
  pub const UNKNOWN: Script = Script(0);

  #[inline(always)]
  pub(crate) const fn from_id(id: u16) -> Script {
    Script(id)
  }

  #[inline(always)]
  pub const fn id(self) -> u16 {
    self.0
  }
}

/// The `Script_Extensions` value of one code point.
#[derive(Clone, Copy, Debug)]
pub struct ScriptSet {
  cp: u32,
  set: u16,
}

impl ScriptSet {
  /// Whether the set contains `target`.
  pub fn contains(self, target: Script) -> bool {
    if self.set == 0 {
      return script(self.cp) == target;
    }
    let index = self.set as usize;
    let offset = table::read_u32(SCX_OFF, index) as usize;
    let length = table::read_u8(SCX_LEN, index) as usize;
    (0..length).any(|item| table::read_u8(SCX_DATA, offset + item) as u16 == target.id())
  }

  /// Iterate the scripts in the set.
  pub fn iter(self) -> impl Iterator<Item = Script> + 'static {
    let single = (self.set == 0).then(|| script(self.cp));
    let (offset, length) = if self.set == 0 {
      (0, 0)
    } else {
      let index = self.set as usize;
      (
        table::read_u32(SCX_OFF, index) as usize,
        table::read_u8(SCX_LEN, index) as usize,
      )
    };
    (0..length)
      .map(move |item| Script::from_id(table::read_u8(SCX_DATA, offset + item) as u16))
      .chain(single)
  }
}

/// A code point sequence in a `\p{...}` string property.
#[derive(Clone, Copy, Debug)]
pub struct Sequence {
  word: usize,
}

impl Sequence {
  /// Number of code points in the sequence.
  #[inline]
  pub fn len(self) -> usize {
    table::read_u32(STRING_PROP_SEQ, self.word) as usize
  }

  /// Whether the sequence contains no code points.
  #[inline]
  pub fn is_empty(self) -> bool {
    self.len() == 0
  }

  /// Code point at `index`; `index` must be lower than [`Sequence::len`].
  #[inline]
  pub fn cp(self, index: usize) -> u32 {
    table::read_u32(STRING_PROP_SEQ, self.word + 1 + index)
  }

  /// Iterate the sequence.
  pub fn iter(self) -> impl Iterator<Item = u32> + 'static {
    (0..self.len()).map(move |index| self.cp(index))
  }

  /// Compare with a code point slice.
  pub fn eq_slice(self, other: &[u32]) -> bool {
    self.len() == other.len() && self.iter().zip(other).all(|(left, right)| left == *right)
  }
}

/// A `\p{...}` property of strings.
#[derive(Clone, Copy, Debug)]
pub struct StringProperty {
  kind: StringPropertyKind,
}

impl StringProperty {
  #[inline(always)]
  fn meta(self) -> (usize, usize, usize, usize) {
    let base = self.kind as usize * 4;
    (
      table::read_u32(STRING_PROP_META, base) as usize,
      table::read_u32(STRING_PROP_META, base + 1) as usize,
      table::read_u32(STRING_PROP_META, base + 2) as usize,
      table::read_u32(STRING_PROP_META, base + 3) as usize,
    )
  }

  /// Sorted ranges of single code points with the property.
  pub fn range_li(self) -> impl Iterator<Item = (u32, u32)> + 'static {
    let (start, length, ..) = self.meta();
    (0..length).map(move |index| {
      let position = (start + index) * 2;
      (
        table::read_u32(STRING_PROP_RANGE, position),
        table::read_u32(STRING_PROP_RANGE, position + 1),
      )
    })
  }

  /// Sorted multi-code-point sequences with the property.
  pub fn sequence_li(self) -> impl Iterator<Item = Sequence> + 'static {
    let (_, _, start, length) = self.meta();
    let mut word = start;
    (0..length).map(move |_| {
      let sequence = Sequence { word };
      let sequence_len = table::read_u32(STRING_PROP_SEQ, word) as usize;
      word += 1 + sequence_len;
      sequence
    })
  }

  /// Whether a single code point is in the property's range set.
  pub fn contains_char(self, cp: u32) -> bool {
    let (start, length, ..) = self.meta();
    let mut low = 0;
    let mut high = length;
    while low < high {
      let middle = (low + high) / 2;
      let position = (start + middle) * 2;
      let range_start = table::read_u32(STRING_PROP_RANGE, position);
      let range_end = table::read_u32(STRING_PROP_RANGE, position + 1);
      if cp < range_start {
        high = middle;
      } else if cp > range_end {
        low = middle + 1;
      } else {
        return true;
      }
    }
    false
  }

  /// Whether a code point slice is in the property.
  pub fn contains_sequence(self, cp_li: &[u32]) -> bool {
    if cp_li.len() == 1 {
      return self.contains_char(cp_li[0]);
    }
    self.sequence_li().any(|sequence| sequence.eq_slice(cp_li))
  }
}

/// General category of a code point.
///
/// The result is always a specific category: surrogate code points report
/// [`GeneralCategory::Surrogate`], while unassigned code points, including
/// values above U+10FFFF, report [`GeneralCategory::Unassigned`].  The group
/// variants such as [`GeneralCategory::Letter`] are accepted only by
/// [`is_general_category`] and are never returned here.
#[inline]
pub fn general_category(cp: u32) -> GeneralCategory {
  if cp > MAX_CODE_POINT {
    return GeneralCategory::Unassigned;
  }
  GC_BY_INDEX[table::gc_index(cp) as usize]
}

/// Whether a code point belongs to a specific category or category group.
pub fn is_general_category(cp: u32, category: GeneralCategory) -> bool {
  let actual = general_category(cp);
  if actual == category {
    return true;
  }
  match category {
    GeneralCategory::Other => matches!(
      actual,
      GeneralCategory::Control
        | GeneralCategory::Format
        | GeneralCategory::Unassigned
        | GeneralCategory::PrivateUse
        | GeneralCategory::Surrogate
    ),
    GeneralCategory::Letter => matches!(
      actual,
      GeneralCategory::LowercaseLetter
        | GeneralCategory::ModifierLetter
        | GeneralCategory::OtherLetter
        | GeneralCategory::TitlecaseLetter
        | GeneralCategory::UppercaseLetter
    ),
    GeneralCategory::CasedLetter => matches!(
      actual,
      GeneralCategory::LowercaseLetter
        | GeneralCategory::TitlecaseLetter
        | GeneralCategory::UppercaseLetter
    ),
    GeneralCategory::Mark => matches!(
      actual,
      GeneralCategory::SpacingMark
        | GeneralCategory::EnclosingMark
        | GeneralCategory::NonspacingMark
    ),
    GeneralCategory::Number => matches!(
      actual,
      GeneralCategory::DecimalNumber | GeneralCategory::LetterNumber | GeneralCategory::OtherNumber
    ),
    GeneralCategory::Punctuation => matches!(
      actual,
      GeneralCategory::ConnectorPunctuation
        | GeneralCategory::DashPunctuation
        | GeneralCategory::ClosePunctuation
        | GeneralCategory::FinalPunctuation
        | GeneralCategory::InitialPunctuation
        | GeneralCategory::OtherPunctuation
        | GeneralCategory::OpenPunctuation
    ),
    GeneralCategory::Symbol => matches!(
      actual,
      GeneralCategory::CurrencySymbol
        | GeneralCategory::ModifierSymbol
        | GeneralCategory::MathSymbol
        | GeneralCategory::OtherSymbol
    ),
    GeneralCategory::Separator => matches!(
      actual,
      GeneralCategory::LineSeparator
        | GeneralCategory::ParagraphSeparator
        | GeneralCategory::SpaceSeparator
    ),
    _ => false,
  }
}

/// Whether a code point has a Unicode binary property.
#[inline]
pub fn has_binary_property(cp: u32, property: BinaryProperty) -> bool {
  cp <= MAX_CODE_POINT && table::flag(cp) & property.bit() != 0
}

/// ECMAScript `WhiteSpace`: ASCII tab/vertical tab/form feed/space, `Zs`, and
/// U+FEFF.  Line terminators are deliberately excluded.
#[inline(always)]
pub fn is_whitespace(cp: u32) -> bool {
  if cp < 0x80 {
    return matches!(cp, 0x09 | 0x0B | 0x0C | 0x20);
  }
  cp <= MAX_CODE_POINT && table::flag(cp) & JS_WHITESPACE_BIT != 0
}

/// ECMAScript `LineTerminator`: LF, CR, LS and PS.
#[inline(always)]
pub fn is_line_terminator(cp: u32) -> bool {
  matches!(cp, 0x0A | 0x0D | 0x2028 | 0x2029)
}

/// ECMAScript `IdentifierStart`: `$`, `_`, ASCII letters, or Unicode
/// `ID_Start`.
#[inline(always)]
pub fn is_id_start(cp: u32) -> bool {
  if cp < 0x80 {
    return cp == 0x24 || cp == 0x5F || cp.wrapping_sub(0x41) < 26 || cp.wrapping_sub(0x61) < 26;
  }
  has_binary_property(cp, BinaryProperty::IdStart)
}

/// ECMAScript `IdentifierPart`: `$`, `_`, ASCII digits/letters, ZWNJ, ZWJ, or
/// Unicode `ID_Continue`.
#[inline(always)]
pub fn is_id_continue(cp: u32) -> bool {
  if cp < 0x80 {
    return cp == 0x24
      || cp == 0x5F
      || cp.wrapping_sub(0x30) < 10
      || cp.wrapping_sub(0x41) < 26
      || cp.wrapping_sub(0x61) < 26;
  }
  cp == 0x200C || cp == 0x200D || has_binary_property(cp, BinaryProperty::IdContinue)
}

/// Unicode script of a code point.  Unassigned code points are `Unknown`.
#[inline]
pub fn script(cp: u32) -> Script {
  if cp > MAX_CODE_POINT {
    Script::UNKNOWN
  } else {
    Script(table::script_id(cp) as u16)
  }
}

/// `Script_Extensions` of a code point.  The result is `{ script(cp) }` when
/// the code point has no explicit extension.
#[inline]
pub fn script_extension(cp: u32) -> ScriptSet {
  if cp > MAX_CODE_POINT {
    return ScriptSet {
      cp: MAX_CODE_POINT + 1,
      set: 0,
    };
  }
  ScriptSet {
    cp,
    set: table::scx_set(cp),
  }
}

/// Look up a property of strings.
#[inline]
pub fn string_property(kind: StringPropertyKind) -> StringProperty {
  StringProperty { kind }
}
