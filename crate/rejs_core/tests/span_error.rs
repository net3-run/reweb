use core::mem::size_of;
use std::error::Error as StdError;

use rejs_core::{CoreError, JsErrorKind, SourceLoc, Span};

#[test]
fn span_geometry() {
  let span = Span::new(10, 5);
  assert_eq!(span.end(), 15);
  assert!(!span.is_empty());
  assert!(span.contains(10));
  assert!(span.contains(14));
  assert!(!span.contains(15));
  assert!(!span.contains(9));
  assert!(Span::default().is_empty());
  assert!(Span::new(3, 0).is_empty());

  let merged = Span::new(4, 3).merge(Span::new(10, 2));
  assert_eq!(merged, Span::new(4, 8));
  assert_eq!(Span::new(10, 2).merge(Span::new(4, 3)), Span::new(4, 8));

  // A malformed range saturates instead of panicking or wrapping.
  let saturated = Span::new(u32::MAX - 1, 10);
  assert_eq!(saturated.end(), u32::MAX);
  assert!(saturated.contains(u32::MAX - 1));
}

#[test]
fn source_primitive_layout_is_compact() {
  assert_eq!(size_of::<Span>(), 8);
  assert_eq!(size_of::<SourceLoc>(), 8);
  assert_eq!(SourceLoc::new(3, 7).line, 3);
  assert_eq!(SourceLoc::new(3, 7).col, 7);
}

#[test]
fn core_error_carries_kind_span_and_cause() {
  let inner = CoreError::new(JsErrorKind::Syntax, "unexpected token").with_span(Span::new(3, 5));
  assert_eq!(inner.kind, JsErrorKind::Syntax);
  assert_eq!(inner.span, Some(Span::new(3, 5)));
  assert_eq!(inner.to_string(), "SyntaxError: unexpected token");
  assert!(StdError::source(&inner).is_none());

  let outer = CoreError::new(JsErrorKind::Aggregate, "two failures").with_cause(inner);
  assert_eq!(outer.to_string(), "AggregateError: two failures");
  let source = StdError::source(&outer).expect("aggregate error carries a cause");
  assert_eq!(source.to_string(), "SyntaxError: unexpected token");
}

#[test]
fn error_kind_name_matches_js_constructor() {
  let kind_li = [
    (JsErrorKind::Error, "Error"),
    (JsErrorKind::Eval, "EvalError"),
    (JsErrorKind::Syntax, "SyntaxError"),
    (JsErrorKind::Reference, "ReferenceError"),
    (JsErrorKind::Type, "TypeError"),
    (JsErrorKind::Range, "RangeError"),
    (JsErrorKind::Uri, "URIError"),
    (JsErrorKind::Aggregate, "AggregateError"),
    (JsErrorKind::Suppressed, "SuppressedError"),
    (JsErrorKind::Internal, "InternalError"),
    (JsErrorKind::Interrupt, "Interrupt"),
    (JsErrorKind::MemoryLimit, "MemoryLimit"),
  ];
  for (kind, name) in kind_li {
    assert_eq!(kind.to_string(), name);
  }
}
