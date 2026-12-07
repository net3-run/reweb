use std::result;

use thiserror::Error;

/// Errors raised by the collector and its allocators.
#[derive(Debug, Error)]
pub enum Error {
  /// The requested nursery size is zero or above the supported maximum.
  #[error("invalid nursery size {size}; the maximum is {max}")]
  InvalidSize { size: usize, max: usize },
  /// A cell is too large for the 32-bit header length field.
  #[error("cell size {size} exceeds the 32-bit header limit")]
  CellTooLarge { size: usize },
  /// The operating system refused to reserve memory.
  #[error("virtual memory reservation failed")]
  Allocation,
  /// A reserved region or heap pointer does not fit the 48-bit value payload.
  #[error("heap address is outside the 48-bit value range")]
  AddressRange,
  /// Old-generation occupancy exceeded the configured memory limit.
  #[error("memory limit exceeded")]
  MemoryLimit,
  /// Minor collection was requested before an upper layer registered its roots.
  #[error("minor collection requires a registered RootHook")]
  MissingRootHook,
}

pub type Result<T> = result::Result<T, Error>;
