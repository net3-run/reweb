//! Unified error kind and core error payload.

use std::result;

use thiserror::Error;

use crate::span::Span;

/// ECMAScript error category.
///
/// The names match the JavaScript error constructors where one exists.
/// `Internal`, `Interrupt` and `MemoryLimit` are engine control signals that
/// the VM maps to the corresponding internal mechanism.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, Error)]
pub enum JsErrorKind {
  /// Generic `Error`.
  #[error("Error")]
  Error,
  /// `EvalError`.
  #[error("EvalError")]
  Eval,
  /// `SyntaxError`.
  #[error("SyntaxError")]
  Syntax,
  /// `ReferenceError`.
  #[error("ReferenceError")]
  Reference,
  /// `TypeError`.
  #[error("TypeError")]
  Type,
  /// `RangeError`.
  #[error("RangeError")]
  Range,
  /// `URIError`.
  #[error("URIError")]
  Uri,
  /// `AggregateError`.
  #[error("AggregateError")]
  Aggregate,
  /// `SuppressedError`.
  #[error("SuppressedError")]
  Suppressed,
  /// Engine invariant violation.
  #[error("InternalError")]
  Internal,
  /// Pending interrupt requested by the host.
  #[error("Interrupt")]
  Interrupt,
  /// Heap or host memory limit reached.
  #[error("MemoryLimit")]
  MemoryLimit,
}

/// Error payload shared by every compiler and runtime stage.
#[derive(Debug, Error)]
#[error("{kind}: {message}")]
pub struct CoreError {
  /// Error category.
  pub kind: JsErrorKind,
  /// Human-readable message without the category prefix.
  pub message: String,
  /// Source range, when the error originates from parsed code.
  pub span: Option<Span>,
  /// Single underlying cause for diagnostics.
  ///
  /// `AggregateError`'s list and the two sides of `SuppressedError` are
  /// materialized by the object layer, where they reference GC-managed error
  /// objects; this chain only keeps the compiler/runtime cause.
  #[source]
  pub cause: Option<Box<Self>>,
}

impl CoreError {
  /// Creates an error without a source span or cause.
  pub fn new(kind: JsErrorKind, message: impl Into<String>) -> Self {
    Self {
      kind,
      message: message.into(),
      span: None,
      cause: None,
    }
  }

  /// Attaches a source span.
  #[must_use]
  pub fn with_span(mut self, span: Span) -> Self {
    self.span = Some(span);
    self
  }

  /// Attaches an underlying error.
  #[must_use]
  pub fn with_cause(mut self, cause: Self) -> Self {
    self.cause = Some(Box::new(cause));
    self
  }
}

/// Result type used across `rejs_core`.
pub type Result<T> = result::Result<T, CoreError>;
