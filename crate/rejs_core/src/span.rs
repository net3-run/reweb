//! Byte ranges and line/column positions in the source text.

/// A half-open byte range `[start, start + len)` in the source buffer.
#[derive(Copy, Clone, Debug, Default, Eq, PartialEq, Hash)]
#[repr(C)]
pub struct Span {
  /// Offset of the first byte, relative to the source start.
  pub start: u32,
  /// Number of bytes in the range.
  pub len: u32,
}

impl Span {
  /// Creates a span from an offset and a byte length.
  #[inline]
  pub const fn new(start: u32, len: u32) -> Self {
    Self { start, len }
  }

  /// Exclusive end offset, saturated at `u32::MAX` for malformed ranges.
  #[inline]
  pub const fn end(self) -> u32 {
    self.start.saturating_add(self.len)
  }

  /// Whether the range covers no bytes.
  #[inline]
  pub const fn is_empty(self) -> bool {
    self.len == 0
  }

  /// Whether `pos` lies inside the half-open range.
  #[inline]
  pub const fn contains(self, pos: u32) -> bool {
    pos >= self.start && pos < self.end()
  }

  /// Smallest span covering both inputs.
  #[inline]
  pub const fn merge(self, other: Self) -> Self {
    let start = if self.start < other.start {
      self.start
    } else {
      other.start
    };
    let self_end = self.end();
    let other_end = other.end();
    let end = if self_end > other_end {
      self_end
    } else {
      other_end
    };
    Self::new(start, end - start)
  }
}

/// One-based line and column position.
#[derive(Copy, Clone, Debug, Default, Eq, PartialEq, Hash)]
#[repr(C)]
pub struct SourceLoc {
  /// One-based line number; zero means unknown.
  pub line: u32,
  /// One-based column number; zero means unknown.
  pub col: u32,
}

impl SourceLoc {
  /// Creates a source location.
  #[inline]
  pub const fn new(line: u32, col: u32) -> Self {
    Self { line, col }
  }
}
