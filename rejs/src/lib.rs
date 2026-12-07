#![cfg_attr(docsrs, feature(doc_cfg))]

// Feature gates only mark optional engine layers as linked for now; the
// public facade lands in a later card.
#[cfg(feature = "intl")]
use rejs_intl as _;
#[cfg(feature = "jit")]
use rejs_jit as _;
#[cfg(feature = "opt-jit")]
use rejs_opt as _;
#[cfg(feature = "snapshot")]
use rejs_snapshot as _;
#[cfg(feature = "temporal")]
use rejs_temporal as _;
#[cfg(feature = "wasm")]
use rejs_wasm as _;

mod error;
pub use error::{Error, Result};
