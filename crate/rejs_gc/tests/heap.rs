use core::ptr::from_ref;

use rejs_core::{HeapTag, Value};
use rejs_gc::{
  CellKind, CellOps, Error, GcHeader, Heap, LARGE_OBJECT_THRESHOLD, Nursery, RootHook, Tracer,
  align8,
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

fn header_of(ptr: *mut GcHeader) -> GcHeader {
  // SAFETY: callers pass a live cell returned by the allocator.
  unsafe { *ptr }
}

#[test]
fn oversized_cell_bypasses_the_nursery() {
  let heap = Heap::new().expect("heap");
  let small = heap
    .alloc_cell(CellKind::ArrayBuf, LARGE_OBJECT_THRESHOLD)
    .expect("threshold-sized cell");
  let small_header = header_of(small);
  assert_eq!(heap.nursery_used(), LARGE_OBJECT_THRESHOLD);
  assert!(!small_header.is_old());
  assert!(!small_header.is_large());

  let nursery_after_small = heap.nursery_used();
  let large_size = LARGE_OBJECT_THRESHOLD + 8;
  let large = heap
    .alloc_cell(CellKind::ArrayBuf, large_size)
    .expect("large cell");
  let large_header = header_of(large);
  assert_eq!(heap.nursery_used(), nursery_after_small);
  assert!(large_header.is_old());
  assert!(large_header.is_large());
  assert_eq!(large_header.byte_len() as usize, align8(large_size));
  assert!(heap.old_used() >= align8(large_size));
}

#[test]
fn nursery_bounds_use_wrapping_subtraction() {
  let nursery = Nursery::with_capacity(64 * 1024).expect("nursery");
  let start = nursery.start_addr();
  let end = start + nursery.capacity();
  assert!(nursery.contains_addr(start));
  assert!(nursery.contains_addr(start + 8));
  assert!(!nursery.contains_addr(end));
  assert!(!nursery.contains_addr(start.wrapping_sub(8)));

  let heap = Heap::new().expect("heap");
  let cell = heap.alloc_cell(CellKind::Obj, 16).expect("cell");
  assert!(heap.is_in_nursery(cell.cast::<u8>()));
  let outside = Box::new(0u8);
  assert!(!heap.is_in_nursery(from_ref(&*outside)));
}

#[test]
#[cfg_attr(miri, ignore)]
fn one_million_short_lived_allocations_promote_ten_percent() {
  let heap = heap_with_hook();
  let mut id_li = Vec::new();
  let mut promoted = 0;
  let mut nursery_byte = 0;
  for index in 0..1_000_000usize {
    let ptr = heap.alloc_cell(CellKind::Obj, 16).expect("cell");
    if index % 10 == 0 {
      let value = Value::from_heap_ptr(ptr, HeapTag::Cell);
      id_li.push(heap.persistent_alloc(value));
    }
    if index % 1000 == 999 {
      let stat = heap.collect_minor().expect("collection");
      promoted += stat.promoted;
      nursery_byte += stat.nursery_byte;
      for id in id_li.drain(..) {
        assert!(heap.persistent_free(id));
      }
    }
  }
  assert_eq!(promoted, 100_000);
  assert_eq!(nursery_byte, 16_000_000);
  assert_eq!(heap.old_used(), 100_000 * 16);
  assert_eq!(heap.nursery_used(), 0);
}

#[test]
fn memory_limit_is_reported_only_after_evacuation() {
  let heap = heap_with_hook();
  heap.set_memory_limit(0);
  let ptr = heap.alloc_cell(CellKind::Obj, 16).expect("nursery cell");
  let value = Value::from_heap_ptr(ptr, HeapTag::Cell);
  let handle = heap.alloc_handle(value);

  let error = heap.collect_minor().expect_err("limit must be reported");
  assert!(matches!(error, Error::MemoryLimit));
  assert_eq!(
    heap.nursery_used(),
    0,
    "evacuation completed before the error"
  );

  let promoted = heap.handle_get(handle);
  assert_ne!(promoted.to_bits(), value.to_bits());
  // SAFETY: the updated handle points at the promoted live cell.
  let promoted_header = unsafe { *promoted.as_heap_ptr::<GcHeader>(HeapTag::Cell) };
  assert!(promoted_header.is_old());
  assert!(heap.old_used() > 0);
}

#[test]
fn alloc_payload_aligns_the_total_size() {
  let heap = Heap::new().expect("heap");
  let ptr = heap.alloc_payload(CellKind::Str, 1).expect("cell");
  assert_eq!(header_of(ptr).byte_len(), 16);
  let ptr = heap.alloc_payload(CellKind::Str, 8).expect("cell");
  assert_eq!(header_of(ptr).byte_len(), 16);
  let ptr = heap.alloc_payload(CellKind::Str, 9).expect("cell");
  assert_eq!(header_of(ptr).byte_len(), 24);
}

#[test]
fn oversized_sizes_are_rejected_before_alignment() {
  let heap = Heap::new().expect("heap");
  assert!(matches!(
    heap.alloc_cell(CellKind::Obj, usize::MAX),
    Err(Error::CellTooLarge { .. })
  ));
  assert!(matches!(
    heap.alloc_payload(CellKind::Obj, usize::MAX),
    Err(Error::CellTooLarge { .. })
  ));
}

#[test]
fn remembered_slot_keeps_old_to_young_pointer_alive() {
  let heap = heap_with_hook();
  let owner = heap
    .alloc_cell(CellKind::Obj, LARGE_OBJECT_THRESHOLD + 16)
    .expect("large owner");
  // SAFETY: the allocator initialised the header of the large cell.
  let owner_header = unsafe { *owner };
  assert!(owner_header.is_old());
  assert!(owner_header.is_large());

  let slot = owner.wrapping_add(1).cast::<Value>();
  let child = heap.alloc_cell(CellKind::Obj, 16).expect("child");
  let child_value = Value::from_heap_ptr(child, HeapTag::Cell);
  // SAFETY: `slot` is the first payload slot of the live owner cell.
  unsafe { slot.write(child_value) };
  // SAFETY: both pointers are live and no collection is in progress.
  unsafe { heap.write_barrier(owner, slot) };

  let stat = heap.collect_minor().expect("collection");
  assert_eq!(stat.promoted, 1, "the remembered slot roots the child");
  // SAFETY: the remembered slot was updated in place and remains live.
  let promoted = unsafe { slot.read() };
  assert_ne!(promoted.to_bits(), child_value.to_bits());
  // SAFETY: the updated value points at a promoted live cell.
  let promoted_header = unsafe { *promoted.as_heap_ptr::<GcHeader>(HeapTag::Cell) };
  assert!(promoted_header.is_old());
  assert_eq!(heap.nursery_used(), 0);
}
