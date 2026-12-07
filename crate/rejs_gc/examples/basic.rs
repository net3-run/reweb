//! Minimal allocation, rooting and minor-collection flow.

use rejs_core::{HeapTag, Value};
use rejs_gc::{CellKind, CellOps, GcHeader, Heap, RootHook, Tracer};

fn scan_stack(_tracer: &mut Tracer, _opaque: usize) {}

fn sweep_atom(_mark: bool, _opaque: usize) {}

fn trace_obj(_header: *mut GcHeader, _tracer: &mut Tracer) {}

fn main() -> rejs_gc::Result<()> {
  let heap = Heap::new()?;
  heap.set_root_hook(RootHook {
    scan_stack,
    sweep_atom,
    opaque: 0,
  });
  heap.register_cell_ops(
    CellKind::Obj,
    CellOps {
      trace: trace_obj,
      finalize: None,
    },
  );

  let scope = heap.handle_scope();
  let cell = heap.alloc_cell(CellKind::Obj, 16)?;
  let value = Value::from_heap_ptr(cell, HeapTag::Cell);
  let handle = scope.alloc(value);

  let stat = heap.collect_minor()?;
  assert_eq!(stat.promoted, 1);

  let moved = heap.handle_get(handle);
  assert_ne!(moved.to_bits(), value.to_bits());
  // SAFETY: the handle now points at the promoted live cell.
  let header = unsafe { *moved.as_heap_ptr::<GcHeader>(HeapTag::Cell) };
  assert!(header.is_old());
  Ok(())
}
