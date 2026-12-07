use std::result;

use thiserror::Error;

/// Error type placeholder; concrete variants are added by later cards.
#[derive(Debug, Error)]
#[error("rejs_snapshot error")]
pub struct Error;

pub type Result<T> = result::Result<T, Error>;
