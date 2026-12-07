//! Behavioural tests for the `GcTrace` derive macro.

use core::marker::PhantomData;

use rejs_macro::GcTrace;

mod mock_gc {
  use core::marker::PhantomData;

  pub trait GcTrace {
    fn trace(&self, tracer: &mut Tracer);
  }

  #[derive(Default)]
  pub struct Tracer {
    pub addr_li: Vec<usize>,
  }

  impl Tracer {
    pub fn new() -> Self {
      Self::default()
    }
  }

  #[derive(Clone, Copy)]
  pub struct GcPtr<T> {
    pub addr: usize,
    pub _marker: PhantomData<T>,
  }

  impl<T> GcPtr<T> {
    pub const fn new(addr: usize) -> Self {
      Self {
        addr,
        _marker: PhantomData,
      }
    }
  }

  impl<T> GcTrace for GcPtr<T> {
    fn trace(&self, tracer: &mut Tracer) {
      tracer.addr_li.push(self.addr);
    }
  }

  /// Tagged value; an odd payload models a heap pointer.
  #[derive(Clone, Copy)]
  pub struct Value(pub u64);

  impl Value {
    pub const fn new(bits: u64) -> Self {
      Self(bits)
    }
  }

  impl GcTrace for Value {
    fn trace(&self, tracer: &mut Tracer) {
      if self.0 & 1 == 1 {
        tracer.addr_li.push(self.0 as usize);
      }
    }
  }

  /// Wrapper that is traced only when annotated with `#[gc(trace)]`.
  #[derive(Clone, Copy)]
  pub struct MaybePtr<T>(pub Option<GcPtr<T>>);

  impl<T> GcTrace for MaybePtr<T> {
    fn trace(&self, tracer: &mut Tracer) {
      if let Some(ptr) = &self.0 {
        GcTrace::trace(ptr, tracer);
      }
    }
  }
}

#[derive(GcTrace)]
#[gc(crate = crate::mock_gc)]
struct Pair {
  head: mock_gc::GcPtr<u8>,
  tail: mock_gc::Value,
  count: u32,
  #[gc(skip)]
  ignored: mock_gc::Value,
  #[gc(trace)]
  maybe: mock_gc::MaybePtr<u8>,
}

#[derive(GcTrace)]
#[gc(crate = crate::mock_gc)]
struct Tuple(mock_gc::GcPtr<u8>, u32);

#[derive(GcTrace)]
#[gc(crate = crate::mock_gc)]
struct SlotPair {
  slot_li: [mock_gc::Value; 3],
  count: u8,
}

#[derive(GcTrace)]
#[gc(crate = crate::mock_gc)]
enum Node {
  Leaf,
  Single(mock_gc::GcPtr<u8>),
  Branch {
    left: mock_gc::GcPtr<u8>,
    right: mock_gc::Value,
    tag: u8,
  },
  Slot([mock_gc::Value; 2]),
  Skipped(#[gc(skip)] mock_gc::GcPtr<u8>),
}

#[derive(GcTrace)]
#[gc(crate = crate::mock_gc)]
struct Tagged<T: mock_gc::GcTrace> {
  ptr: mock_gc::GcPtr<u8>,
  #[gc(trace)]
  payload: T,
}

#[derive(GcTrace)]
#[gc(crate = crate::mock_gc)]
struct Marked {
  ptr: mock_gc::GcPtr<u8>,
  _marker: PhantomData<mock_gc::GcPtr<u8>>,
}

#[derive(GcTrace)]
#[gc(crate = crate::mock_gc)]
struct Nested {
  grid: [[mock_gc::Value; 2]; 2],
}

#[derive(GcTrace)]
#[gc(crate = crate::mock_gc)]
struct Wrapped {
  #[gc(trace)]
  slot_li: [mock_gc::MaybePtr<u8>; 2],
}

#[derive(GcTrace)]
#[gc(crate = crate::mock_gc)]
enum Void {}

#[derive(GcTrace)]
#[gc(crate = crate::mock_gc)]
struct Unit;

#[derive(GcTrace)]
#[gc(crate = crate::mock_gc)]
struct Borrowed<'a> {
  ptr: mock_gc::GcPtr<u8>,
  payload: &'a u8,
}

#[derive(GcTrace)]
#[gc(crate = crate::mock_gc, allow_finalizer)]
struct Finalized {
  name: String,
  ptr: mock_gc::GcPtr<u8>,
}

#[test]
fn struct_traces_pointer_field_only() {
  let pair = Pair {
    head: mock_gc::GcPtr::new(0x1000),
    tail: mock_gc::Value::new(0x2001),
    count: 7,
    ignored: mock_gc::Value::new(0x3001),
    maybe: mock_gc::MaybePtr(Some(mock_gc::GcPtr::new(0x4000))),
  };
  let Pair { count, ignored, .. } = &pair;
  assert_eq!(*count, 7);
  assert_eq!(ignored.0, 0x3001);
  let mut tracer = mock_gc::Tracer::new();
  mock_gc::GcTrace::trace(&pair, &mut tracer);
  assert_eq!(tracer.addr_li, [0x1000, 0x2001, 0x4000]);

  let empty = mock_gc::MaybePtr::<u8>(None);
  let mut tracer = mock_gc::Tracer::new();
  mock_gc::GcTrace::trace(&empty, &mut tracer);
  assert!(tracer.addr_li.is_empty());
}

#[test]
fn tuple_struct_traces_first_field() {
  let value = Tuple(mock_gc::GcPtr::new(0x55), 9);
  assert_eq!(value.1, 9);
  let mut tracer = mock_gc::Tracer::new();
  mock_gc::GcTrace::trace(&value, &mut tracer);
  assert_eq!(tracer.addr_li, [0x55]);
}

#[test]
fn enum_traces_each_variant_shape() {
  let mut tracer = mock_gc::Tracer::new();
  mock_gc::GcTrace::trace(&Node::Leaf, &mut tracer);
  assert!(tracer.addr_li.is_empty());

  let mut tracer = mock_gc::Tracer::new();
  mock_gc::GcTrace::trace(&Node::Single(mock_gc::GcPtr::new(1)), &mut tracer);
  assert_eq!(tracer.addr_li, [1]);

  let branch = Node::Branch {
    left: mock_gc::GcPtr::new(2),
    right: mock_gc::Value::new(0x11),
    tag: 7,
  };
  if let Node::Branch { tag, .. } = &branch {
    assert_eq!(*tag, 7);
  }
  let mut tracer = mock_gc::Tracer::new();
  mock_gc::GcTrace::trace(&branch, &mut tracer);
  assert_eq!(tracer.addr_li, [2, 0x11]);

  let mut tracer = mock_gc::Tracer::new();
  mock_gc::GcTrace::trace(
    &Node::Slot([mock_gc::Value::new(0x21), mock_gc::Value::new(0x42)]),
    &mut tracer,
  );
  assert_eq!(tracer.addr_li, [0x21]);

  let skipped = Node::Skipped(mock_gc::GcPtr::new(3));
  if let Node::Skipped(ptr) = &skipped {
    assert_eq!(ptr.addr, 3);
  }
  let mut tracer = mock_gc::Tracer::new();
  mock_gc::GcTrace::trace(&skipped, &mut tracer);
  assert!(tracer.addr_li.is_empty());
}

#[test]
fn struct_array_field_traces_each_slot() {
  let value = SlotPair {
    slot_li: [
      mock_gc::Value::new(0x11),
      mock_gc::Value::new(0x22),
      mock_gc::Value::new(0x33),
    ],
    count: 3,
  };
  assert_eq!(value.count, 3);
  let mut tracer = mock_gc::Tracer::new();
  mock_gc::GcTrace::trace(&value, &mut tracer);
  assert_eq!(tracer.addr_li, [0x11, 0x33]);
}

#[test]
fn generic_struct_traces_pointer_field() {
  let value = Tagged {
    ptr: mock_gc::GcPtr::new(0x77),
    payload: mock_gc::Value::new(0x31),
  };
  assert_eq!(value.payload.0, 0x31);
  let mut tracer = mock_gc::Tracer::new();
  mock_gc::GcTrace::trace(&value, &mut tracer);
  assert_eq!(tracer.addr_li, [0x77, 0x31]);
}

#[test]
fn phantom_marker_is_not_traced() {
  let value = Marked {
    ptr: mock_gc::GcPtr::new(0x12),
    _marker: PhantomData,
  };
  let mut tracer = mock_gc::Tracer::new();
  mock_gc::GcTrace::trace(&value, &mut tracer);
  assert_eq!(tracer.addr_li, [0x12]);
}

#[test]
fn nested_array_traces_each_slot() {
  let value = Nested {
    grid: [
      [mock_gc::Value::new(0x11), mock_gc::Value::new(0x22)],
      [mock_gc::Value::new(0x33), mock_gc::Value::new(0x44)],
    ],
  };
  let mut tracer = mock_gc::Tracer::new();
  mock_gc::GcTrace::trace(&value, &mut tracer);
  assert_eq!(tracer.addr_li, [0x11, 0x33]);
}

#[test]
fn forced_trace_visits_array_elements() {
  let value = Wrapped {
    slot_li: [
      mock_gc::MaybePtr(Some(mock_gc::GcPtr::new(5))),
      mock_gc::MaybePtr(None),
    ],
  };
  let mut tracer = mock_gc::Tracer::new();
  mock_gc::GcTrace::trace(&value, &mut tracer);
  assert_eq!(tracer.addr_li, [5]);
}

#[test]
fn empty_shape_traces_nothing() {
  let mut tracer = mock_gc::Tracer::new();
  mock_gc::GcTrace::trace(&Unit, &mut tracer);
  assert!(tracer.addr_li.is_empty());
  let _uninhabited: Option<&Void> = None;
}

#[test]
fn lifetime_generic_traces_pointer_field() {
  let payload = 11_u8;
  let value = Borrowed {
    ptr: mock_gc::GcPtr::new(0x99),
    payload: &payload,
  };
  assert_eq!(*value.payload, 11);
  let mut tracer = mock_gc::Tracer::new();
  mock_gc::GcTrace::trace(&value, &mut tracer);
  assert_eq!(tracer.addr_li, [0x99]);
}

#[test]
fn allow_finalizer_skips_drop_assertion() {
  let value = Finalized {
    name: "nursery".to_owned(),
    ptr: mock_gc::GcPtr::new(0x88),
  };
  assert_eq!(value.name, "nursery");
  let mut tracer = mock_gc::Tracer::new();
  mock_gc::GcTrace::trace(&value, &mut tracer);
  assert_eq!(tracer.addr_li, [0x88]);
}
