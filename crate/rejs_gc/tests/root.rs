use rejs_core::{HeapTag, Value};
use rejs_gc::{
  CellKind, CellOps, EscapeHandleScope, GcHeader, HANDLE_PAGE_SIZE, Heap, RootHook, Tracer,
};

fn noop_trace(_header: *mut GcHeader, _tracer: &mut Tracer) {}

fn noop_scan(_tracer: &mut Tracer, _opaque: usize) {}

fn noop_sweep(_mark: bool, _opaque: usize) {}

fn heap_with_hook() -> Heap {
  let heap = Heap::new().expect("heap");
  heap.set_root_hook(RootHook {
    scan_stack: noop_scan,
    sweep_atom: noop_sweep,
    opaque: 0,
  });
  heap.register_cell_ops(
    CellKind::Obj,
    CellOps {
      trace: noop_trace,
      finalize: None,
    },
  );
  heap
}

fn new_cell(heap: &Heap) -> Value {
  let ptr = heap.alloc_cell(CellKind::Obj, 16).expect("cell");
  Value::from_heap_ptr(ptr, HeapTag::Cell)
}

fn header_of(value: Value) -> GcHeader {
  // SAFETY: every value built by these tests points at a live cell whose
  // first word is a `GcHeader`.
  unsafe { *value.as_heap_ptr::<GcHeader>(HeapTag::Cell) }
}

#[test]
fn nested_scope_pages_escape_and_collections_keep_handles_valid() {
  let heap = heap_with_hook();
  let outer = heap.handle_scope();
  let mut handle_li = Vec::new();
  for _ in 0..1200 {
    let value = new_cell(&heap);
    let handle = outer.alloc(value);
    handle_li.push((handle, heap.handle_slot(handle), value));
  }
  assert!(heap.handle_page_count() >= 3);
  assert_eq!(heap.handle_count(), 1200);

  let inner = heap.handle_scope();
  for _ in 0..600 {
    let _ = inner.alloc(new_cell(&heap));
  }
  let escaped_value = new_cell(&heap);
  let escaped = EscapeHandleScope::new(inner).escape(escaped_value);
  assert_eq!(heap.handle_count(), 1201);
  assert_eq!(heap.handle_get(escaped).to_bits(), escaped_value.to_bits());
  let escaped_slot = heap.handle_slot(escaped);

  let stat = heap.collect_minor().expect("first collection");
  assert_eq!(stat.promoted, 1201);
  assert_eq!(stat.nursery_byte, (1200 + 600 + 1) * 16);
  assert_eq!(heap.nursery_used(), 0);

  for (handle, slot, old) in &handle_li {
    assert_eq!(
      heap.handle_slot(*handle),
      *slot,
      "slot addresses never move"
    );
    let value = heap.handle_get(*handle);
    assert_ne!(value.to_bits(), old.to_bits());
    let header = header_of(value);
    assert!(header.is_old());
    assert_eq!(header.kind(), CellKind::Obj);
  }

  let escaped_now = heap.handle_get(escaped);
  assert_ne!(escaped_now.to_bits(), escaped_value.to_bits());
  assert!(header_of(escaped_now).is_old());
  assert_eq!(heap.handle_slot(escaped), escaped_slot);

  for _ in 0..700 {
    let value = new_cell(&heap);
    let handle = outer.alloc(value);
    let slot = heap.handle_slot(handle);
    handle_li.push((handle, slot, value));
  }
  let stat = heap.collect_minor().expect("second collection");
  assert_eq!(stat.promoted, 700);
  for (handle, slot, old) in &handle_li {
    assert_eq!(heap.handle_slot(*handle), *slot);
    let value = heap.handle_get(*handle);
    assert_ne!(value.to_bits(), old.to_bits());
    assert!(header_of(value).is_old());
  }
  drop(outer);
  assert_eq!(heap.handle_count(), 0);
}

#[test]
fn persistent_generation_prevents_aba_reuse() {
  let heap = heap_with_hook();
  let first = heap.persistent_alloc(Value::from_i32(7));
  assert_eq!(
    heap.persistent_get(first).expect("live").to_bits(),
    Value::from_i32(7).to_bits()
  );
  assert!(heap.persistent_free(first));
  assert!(heap.persistent_get(first).is_none());
  assert!(!heap.persistent_set(first, Value::from_i32(1)));
  assert!(!heap.persistent_free(first));

  let second = heap.persistent_alloc(Value::from_i32(9));
  assert_eq!(second.index(), first.index(), "free list reuses the slot");
  assert_ne!(second.generation(), first.generation());
  assert_eq!(
    heap.persistent_get(second).unwrap().to_bits(),
    Value::from_i32(9).to_bits()
  );
  assert!(heap.persistent_get(first).is_none());
  assert!(heap.persistent_free(second));
}

#[test]
fn persistent_and_handle_roots_are_updated_by_minor_collection() {
  let heap = heap_with_hook();
  let value = new_cell(&heap);
  let id = heap.persistent_alloc(value);
  let handle = heap.alloc_handle(value);
  let slot = heap.handle_slot(handle);
  assert!(!header_of(value).is_old());

  let stat = heap.collect_minor().expect("collection");
  assert_eq!(stat.promoted, 1, "one cell reachable from two root kinds");
  let promoted = heap.persistent_get(id).expect("persistent root");
  assert_ne!(promoted.to_bits(), value.to_bits());
  assert!(header_of(promoted).is_old());
  assert_eq!(heap.handle_slot(handle), slot);
  assert_eq!(heap.handle_get(handle).to_bits(), promoted.to_bits());

  // SAFETY: the fixed page is alive and the collector updated this slot in
  // place, so the native-side pointer remains readable.
  let stored = unsafe { *slot };
  assert_eq!(stored.to_bits(), promoted.to_bits());
  // SAFETY: native hosts write through the same stable slot.
  unsafe { *slot = Value::from_i32(77) };
  assert_eq!(
    heap.handle_get(handle).to_bits(),
    Value::from_i32(77).to_bits()
  );
}

#[test]
fn escape_can_grow_a_handle_page() {
  let heap = heap_with_hook();
  let outer = heap.handle_scope();
  let first = outer.alloc(Value::from_i32(1));
  for _ in 1..HANDLE_PAGE_SIZE {
    let _ = outer.alloc(Value::from_i32(1));
  }
  assert_eq!(heap.handle_page_count(), 1);
  assert_eq!(heap.handle_count(), HANDLE_PAGE_SIZE);
  let first_slot = heap.handle_slot(first);

  let inner = heap.handle_scope();
  let value = new_cell(&heap);
  let escaped = EscapeHandleScope::new(inner).escape(value);
  assert_eq!(heap.handle_page_count(), 2, "escape allocated a fresh page");
  assert_eq!(heap.handle_count(), HANDLE_PAGE_SIZE + 1);

  // SAFETY: fixed pages survive the vector of page pointers growing.
  let first_value = unsafe { *first_slot };
  assert_eq!(first_value.to_bits(), Value::from_i32(1).to_bits());

  let stat = heap.collect_minor().expect("collection");
  assert_eq!(stat.promoted, 1);
  let promoted = heap.handle_get(escaped);
  assert_ne!(promoted.to_bits(), value.to_bits());
  assert!(header_of(promoted).is_old());
  drop(outer);
  assert_eq!(heap.handle_count(), 0);
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "requires a registered RootHook")]
fn missing_root_hook_panics_in_debug() {
  let heap = Heap::new().expect("heap");
  let _ = heap.collect_minor();
}
