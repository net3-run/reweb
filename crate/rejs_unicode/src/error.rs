use core::{
  error::Error as CoreError,
  fmt::{self, Display, Formatter},
  result::Result as CoreResult,
};

/// Zero-dependency error type placeholder; concrete variants are added by
/// later cards.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct Error;

impl Display for Error {
  fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
    f.write_str("rejs_unicode error")
  }
}

impl CoreError for Error {}

pub type Result<T> = CoreResult<T, Error>;
