use core::{
  mem::size_of,
  ptr::{addr_of_mut, from_mut, from_ref, with_exposed_provenance_mut},
};

use rejs_core::{HeapTag, Value};
use rejs_gc::{CellKind, CellOps, GcHeader, GcPtr, GcTrace as _, Heap, RootHook, Tracer};
use rejs_macro::GcTrace;

#[repr(C)]
pub struct Plain {
  pub header: GcHeader,
}

#[repr(C)]
#[derive(GcTrace)]
pub struct PairCell {
  pub header: GcHeader,
  pub left: GcPtr<Plain>,
  #[gc(trace)]
  pub right: Option<GcPtr<Plain>>,
  pub self_ref: GcPtr<PairCell>,
  pub payload: Value,
  pub tag: u32,
}

#[repr(C)]
#[derive(GcTrace)]
pub struct CycleCell {
  pub header: GcHeader,
  #[gc(trace)]
  pub peer: Option<GcPtr<CycleCell>>,
}

struct HookCtx {
  reg_buf: Vec<Value>,
  mark_count: u32,
  sweep_count: u32,
}

fn trace_pair(header: *mut GcHeader, tracer: &mut Tracer) {
  // SAFETY: `header` points at the first field of a live `PairCell`.
  let cell = unsafe { &*header.cast::<PairCell>() };
  cell.trace(tracer);
}

fn trace_cycle(header: *mut GcHeader, tracer: &mut Tracer) {
  // SAFETY: `header` points at the first field of a live `CycleCell`.
  let cell = unsafe { &*header.cast::<CycleCell>() };
  cell.trace(tracer);
}

fn noop_trace(_header: *mut GcHeader, _tracer: &mut Tracer) {}

fn scan_stack(tracer: &mut Tracer, opaque: usize) {
  // SAFETY: the test exposes a `HookCtx` pointer and keeps it alive for the
  // synchronous collection.
  let ctx = unsafe { &mut *with_exposed_provenance_mut::<HookCtx>(opaque) };
  tracer.trace_slice(&mut ctx.reg_buf);
}

fn sweep_atom(mark: bool, opaque: usize) {
  // SAFETY: the test exposes a `HookCtx` pointer and keeps it alive for the
  // synchronous collection.
  let ctx = unsafe { &mut *with_exposed_provenance_mut::<HookCtx>(opaque) };
  if mark {
    ctx.mark_count += 1;
  } else {
    ctx.sweep_count += 1;
  }
}

fn alloc_plain(heap: &Heap) -> *mut Plain {
  let ptr = heap
    .alloc_cell(CellKind::Upvalue, size_of::<Plain>())
    .expect("plain cell");
  ptr.cast::<Plain>()
}

#[test]
fn root_hook_scans_stack_and_copied_fields_are_forwarded() {
  let heap = Heap::new().expect("heap");
  heap.register_cell_ops(
    CellKind::Obj,
    CellOps {
      trace: trace_pair,
      finalize: None,
    },
  );
  heap.register_cell_ops(
    CellKind::Upvalue,
    CellOps {
      trace: noop_trace,
      finalize: None,
    },
  );

  let solo = alloc_plain(&heap);
  let child = alloc_plain(&heap);
  let pair_ptr = heap
    .alloc_cell(CellKind::Obj, size_of::<PairCell>())
    .expect("pair cell");
  let pair = pair_ptr.cast::<PairCell>();
  // SAFETY: `pair` points at a freshly allocated cell whose header was
  // initialised by the heap. The remaining fields are written exactly once.
  unsafe {
    addr_of_mut!((*pair).left).write(GcPtr::from_ptr(child));
    addr_of_mut!((*pair).right).write(Some(GcPtr::from_ptr(solo)));
    addr_of_mut!((*pair).self_ref).write(GcPtr::from_ptr(pair));
    addr_of_mut!((*pair).payload).write(Value::from_i32(123));
    addr_of_mut!((*pair).tag).write(7);
  }
  let root = Value::from_heap_ptr(pair_ptr, HeapTag::Cell);
  let mut ctx = HookCtx {
    reg_buf: vec![root],
    mark_count: 0,
    sweep_count: 0,
  };
  let opaque = from_mut(&mut ctx).expose_provenance();
  heap.set_root_hook(RootHook {
    scan_stack,
    sweep_atom,
    opaque,
  });

  let stat = heap.collect_minor().expect("collection");
  assert_eq!(stat.promoted, 3, "pair, left child and right child");
  assert_eq!(
    stat.nursery_byte,
    size_of::<Plain>() * 2 + size_of::<PairCell>()
  );
  assert_eq!(ctx.mark_count, 1);
  assert_eq!(ctx.sweep_count, 1);

  let new_root = ctx.reg_buf[0];
  assert_ne!(new_root.to_bits(), root.to_bits());
  // SAFETY: the root hook updated the stack slot to the promoted pair cell,
  // whose fields are fully initialised.
  let pair = unsafe { &*new_root.as_heap_ptr::<PairCell>(HeapTag::Cell) };
  assert!(pair.header.is_old());
  assert_ne!(pair.left.addr(), GcPtr::from_ptr(child).addr());
  assert_eq!(pair.payload.to_bits(), Value::from_i32(123).to_bits());
  assert_eq!(pair.tag, 7);

  let right = pair.right.expect("traced optional pointer");
  assert_eq!(pair.self_ref.addr(), from_ref(pair).expose_provenance());
  // SAFETY: the forwarded left pointer refers to a promoted live cell.
  let left_header = unsafe { *pair.left.as_ptr().cast::<GcHeader>() };
  // SAFETY: the forwarded right pointer refers to a promoted live cell.
  let right_header = unsafe { *right.as_ptr().cast::<GcHeader>() };
  assert!(left_header.is_old());
  assert!(right_header.is_old());
  assert_ne!(pair.left.addr(), right.addr());
}

#[test]
fn mutual_cycle_promotes_each_cell_once() {
  let heap = Heap::new().expect("heap");
  heap.register_cell_ops(
    CellKind::Promise,
    CellOps {
      trace: trace_cycle,
      finalize: None,
    },
  );
  let a_ptr = heap
    .alloc_cell(CellKind::Promise, size_of::<CycleCell>())
    .expect("a");
  let b_ptr = heap
    .alloc_cell(CellKind::Promise, size_of::<CycleCell>())
    .expect("b");
  let a = a_ptr.cast::<CycleCell>();
  let b = b_ptr.cast::<CycleCell>();
  // SAFETY: both cells were freshly allocated and their peer fields are
  // initialised exactly once.
  unsafe {
    addr_of_mut!((*a).peer).write(Some(GcPtr::from_ptr(b)));
    addr_of_mut!((*b).peer).write(Some(GcPtr::from_ptr(a)));
  }
  let root = Value::from_heap_ptr(a_ptr, HeapTag::Cell);
  let mut ctx = HookCtx {
    reg_buf: vec![root],
    mark_count: 0,
    sweep_count: 0,
  };
  let opaque = from_mut(&mut ctx).expose_provenance();
  heap.set_root_hook(RootHook {
    scan_stack,
    sweep_atom,
    opaque,
  });

  let stat = heap.collect_minor().expect("collection");
  assert_eq!(stat.promoted, 2, "each cycle node is promoted once");
  let a_new_value = ctx.reg_buf[0];
  // SAFETY: the stack slot now points at the promoted cycle node.
  let a_new = unsafe { &*a_new_value.as_heap_ptr::<CycleCell>(HeapTag::Cell) };
  let b_new = a_new.peer.expect("a peer");
  assert!(a_new.header.is_old());
  // SAFETY: the forwarded peer points at a promoted live cell.
  let b_header = unsafe { *b_new.as_ptr().cast::<GcHeader>() };
  assert!(b_header.is_old());
  // SAFETY: the forwarded peer points at the promoted partner cell.
  let b_new = unsafe { &*b_new.as_ptr() };
  assert_eq!(
    b_new.peer.expect("b peer").addr(),
    from_ref(a_new).expose_provenance()
  );
}
