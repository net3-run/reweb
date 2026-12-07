//! Single-threaded generational heap for the rejs engine.
//!
//! The crate provides four pieces:
//!
//! - [`GcHeader`], an eight-byte cell header whose bit 0 is a forwarding tag.
//! - [`Nursery`], a lock-free bump-pointer young generation.
//! - Fixed-page [`HandleScope`] roots and the generation-tagged
//!   [`PersistentTable`].
//! - A zero-`dyn` [`RootHook`] through which the VM publishes registers,
//!   shapes and symbol roots without creating a dependency from `rejs_gc` to
//!   `rejs_vm`.
//!
//! Minor collection is a single Cheney pass that promotes survivors directly
//! into the old space, avoiding a survivor semi-space. The old-space allocator
//! in this card is intentionally minimal; card 007 replaces it with paged
//! segments, card tables and block-offset tables.

mod cell;
mod error;
mod header;
mod nursery;
mod root;

use core::{
  cell::{Cell, RefCell},
  mem::take,
};

use cell::{ADDR_MASK, TraceCtx};
pub use cell::{CellOps, CellOpsTable, GcPtr, GcTrace, Tracer};
pub use error::{Error, Result};
pub use header::{CELL_KIND_CAP, CellKind, Color, GcHeader, HEADER_SIZE, align8, total_size};
pub use nursery::{
  LARGE_OBJECT_THRESHOLD, MinorStat, NURSERY_SIZE_DEFAULT, NURSERY_SIZE_MAX, Nursery, OldSpace,
};
use rejs_core::Value;
use root::RootSet;
pub use root::{
  EscapeHandleScope, HANDLE_PAGE_SIZE, Handle, HandleScope, HandleStack, PersistentId,
  PersistentTable, RootHook,
};

/// Owner of the young generation, the old-space allocator and the root set.
///
/// Mutable interior state is wrapped in `Cell`/`RefCell` so a live
/// [`HandleScope`] only borrows the heap immutably while collections and
/// allocations still make progress on the same thread.
pub struct Heap {
  nursery: Nursery,
  old: RefCell<OldSpace>,
  op_table: RefCell<CellOpsTable>,
  root: RefCell<RootSet>,
  remembered: RefCell<Vec<*mut Value>>,
  root_hook: Cell<Option<RootHook>>,
}

impl Heap {
  /// Creates a heap with a 2 MiB nursery.
  pub fn new() -> Result<Self> {
    Self::with_nursery_size(NURSERY_SIZE_DEFAULT)
  }

  /// Creates a heap with a caller-selected nursery size.
  pub fn with_nursery_size(size: usize) -> Result<Self> {
    Ok(Self {
      nursery: Nursery::with_capacity(size)?,
      old: RefCell::new(OldSpace::new()),
      op_table: RefCell::new(CellOpsTable::new()),
      root: RefCell::new(RootSet::new()),
      remembered: RefCell::new(Vec::new()),
      root_hook: Cell::new(None),
    })
  }

  /// Installs the static callbacks for one cell kind.
  pub fn register_cell_ops(&self, kind: CellKind, cell_op: CellOps) {
    self.op_table.borrow_mut().register(kind, cell_op);
  }

  /// Records an old-to-young pointer write for the next minor collection.
  ///
  /// Writes into a young cell are ignored because the nursery is scanned
  /// directly. Writes of non-pointer or old-space values are ignored.
  ///
  /// # Safety
  ///
  /// `owner` must point at a live cell header, `slot` must point at a live
  /// `Value` inside that cell, and no collection may be in progress.
  pub unsafe fn write_barrier(&self, owner: *mut GcHeader, slot: *mut Value) {
    // SAFETY: the caller guarantees that both pointers are live.
    let value = unsafe { slot.read() };
    if !value.is_heap_ptr() {
      return;
    }
    // SAFETY: the caller guarantees a live owner header.
    if !unsafe { (*owner).is_old() } {
      return;
    }
    let addr = (value.to_bits() & ADDR_MASK) as usize;
    if self.nursery.contains_addr(addr) {
      self.remembered.borrow_mut().push(slot);
    }
  }

  /// Registers the upper-layer root scanner and atom sweeper.
  pub fn set_root_hook(&self, hook: RootHook) {
    self.root_hook.set(Some(hook));
  }

  /// Returns the currently installed root hook.
  #[inline]
  pub fn root_hook(&self) -> Option<RootHook> {
    self.root_hook.get()
  }

  /// Allocates one cell whose `byte_len` includes the [`GcHeader`].
  pub fn alloc_cell(&self, kind: CellKind, byte_len: usize) -> Result<*mut GcHeader> {
    debug_assert!(kind != CellKind::Unset, "Unset is not an allocatable kind");
    let byte_len = byte_len.max(HEADER_SIZE);
    if byte_len > u32::MAX as usize - 7 {
      return Err(Error::CellTooLarge { size: byte_len });
    }
    let size = align8(byte_len);
    if size > LARGE_OBJECT_THRESHOLD {
      let ptr = self.old.borrow_mut().alloc(size, true)?;
      write_header(ptr, kind, size, true, true);
      return Ok(ptr);
    }
    if let Some(ptr) = self.nursery.alloc_fast(size) {
      write_header(ptr, kind, size, false, false);
      return Ok(ptr);
    }
    self.collect_minor()?;
    if let Some(ptr) = self.nursery.alloc_fast(size) {
      write_header(ptr, kind, size, false, false);
      return Ok(ptr);
    }
    let ptr = self.old.borrow_mut().alloc(size, false)?;
    write_header(ptr, kind, size, true, false);
    Ok(ptr)
  }

  /// Allocates one cell with `payload_len` bytes after the header.
  pub fn alloc_payload(&self, kind: CellKind, payload_len: usize) -> Result<*mut GcHeader> {
    let byte_len = payload_len
      .checked_add(HEADER_SIZE)
      .ok_or(Error::CellTooLarge { size: usize::MAX })?;
    self.alloc_cell(kind, byte_len)
  }

  /// Runs one minor collection.
  ///
  /// Every survivor is promoted to the old space, its nursery header carries a
  /// bit-0 forwarding pointer during the pass, and the nursery cursor is reset
  /// only after the VM stack, handle pages, persistent slots, remembered
  /// old-to-young slots and all copied cells have been scanned. If old-space
  /// occupancy exceeds the soft limit, evacuation still completes and the
  /// error is reported afterwards. Finalizers are deferred to the old-space
  /// collector.
  pub fn collect_minor(&self) -> Result<MinorStat> {
    let Some(hook) = self.root_hook.get() else {
      debug_assert!(false, "minor collection requires a registered RootHook");
      return Err(Error::MissingRootHook);
    };
    let nursery_byte = self.nursery.used();
    (hook.sweep_atom)(true, hook.opaque);
    let mut old = self.old.borrow_mut();
    let op_table = self.op_table.borrow();
    let mut root = self.root.borrow_mut();
    let mut ctx = TraceCtx::new(&self.nursery, &mut old, &op_table);
    let mut tracer = Tracer::new(&mut ctx);
    (hook.scan_stack)(&mut tracer, hook.opaque);
    root.trace(&mut tracer);
    for slot in take(&mut *self.remembered.borrow_mut()) {
      // SAFETY: remembered slots point into live old-space cells and a minor
      // collection never moves or frees those cells.
      tracer.trace_value_slot(unsafe { &mut *slot });
    }
    tracer.drain();
    let promoted = ctx.moved_count;
    let promoted_byte = ctx.moved_byte;
    drop(ctx);
    self.nursery.reset();
    let old_byte = old.used();
    let over_limit = old.is_over_limit();
    drop(root);
    drop(op_table);
    drop(old);
    (hook.sweep_atom)(false, hook.opaque);
    let stat = MinorStat {
      promoted,
      promoted_byte,
      nursery_byte,
      old_byte,
      over_limit,
    };
    if over_limit {
      return Err(Error::MemoryLimit);
    }
    Ok(stat)
  }

  /// Enters a fixed-page handle scope.
  #[inline]
  pub fn handle_scope(&self) -> HandleScope<'_> {
    let mark = self.root.borrow().handle.used();
    HandleScope::new(self, mark)
  }

  /// Allocates a root at the current scope level.
  #[inline]
  pub fn alloc_handle(&self, value: Value) -> Handle {
    self.root.borrow_mut().handle.push(value)
  }

  /// Reads a root handle.
  #[inline]
  pub fn handle_get(&self, handle: Handle) -> Value {
    self.root.borrow().handle.get(handle)
  }

  /// Address of a root handle slot.
  #[inline]
  pub fn handle_slot(&self, handle: Handle) -> *mut Value {
    self.root.borrow().handle.slot_ptr(handle)
  }

  /// Number of live root handles.
  #[inline]
  pub fn handle_count(&self) -> usize {
    self.root.borrow().handle.used()
  }

  /// Number of fixed pages backing the handle stack.
  #[inline]
  pub fn handle_page_count(&self) -> usize {
    self.root.borrow().handle.page_count()
  }

  /// Creates a persistent root.
  pub fn persistent_alloc(&self, value: Value) -> PersistentId {
    self.root.borrow_mut().persistent.alloc(value)
  }

  /// Reads a persistent root.
  pub fn persistent_get(&self, id: PersistentId) -> Option<Value> {
    self.root.borrow().persistent.get(id)
  }

  /// Replaces a persistent root.
  pub fn persistent_set(&self, id: PersistentId, value: Value) -> bool {
    self.root.borrow_mut().persistent.set(id, value)
  }

  /// Releases a persistent root.
  pub fn persistent_free(&self, id: PersistentId) -> bool {
    self.root.borrow_mut().persistent.free(id)
  }

  /// Bytes handed out by the nursery since the last collection.
  #[inline]
  pub fn nursery_used(&self) -> usize {
    self.nursery.used()
  }

  /// Nursery capacity in bytes.
  #[inline]
  pub fn nursery_capacity(&self) -> usize {
    self.nursery.capacity()
  }

  /// Base address of the nursery region.
  #[inline]
  pub fn nursery_start_addr(&self) -> usize {
    self.nursery.start_addr()
  }

  /// Bytes allocated in old-space segments.
  #[inline]
  pub fn old_used(&self) -> usize {
    self.old.borrow().used()
  }

  /// Current old-space soft limit.
  #[inline]
  pub fn memory_limit(&self) -> usize {
    self.old.borrow().limit()
  }

  /// Changes the old-space soft limit.
  #[inline]
  pub fn set_memory_limit(&self, limit: usize) {
    self.old.borrow_mut().set_limit(limit);
  }

  /// Whether `ptr` points into the nursery.
  #[inline]
  pub fn is_in_nursery(&self, ptr: *const u8) -> bool {
    self.nursery.contains_addr(ptr.expose_provenance())
  }
}

fn write_header(ptr: *mut GcHeader, kind: CellKind, size: usize, old: bool, large: bool) {
  let mut header = GcHeader::new(kind, size as u32, 0);
  if old {
    header.set_old();
  }
  if large {
    header.set_large();
  }
  // SAFETY: `ptr` is a fresh cell of at least `size` aligned bytes.
  unsafe {
    ptr.write(header);
  }
}
