//! Zero-vtable tracing protocol and the fixed `CellOps` dispatch table.
//!
//! `GcTrace` is implemented by object layouts with a static per-type method.
//! The collector invokes `CellOps::trace` for the concrete cell kind, so no
//! virtual table or dynamic dispatch is involved.
//!
//! During minor collection the shared, immutable `trace` method is called on
//! the nursery copy of a cell. Relocated fields are written into the old-space
//! destination at the same byte offset. The nursery copy is never mutated while
//! a shared reference to it exists, which keeps the collector sound under
//! Stacked Borrows.

use core::{
  fmt::{Debug, Formatter, Result as FmtResult},
  marker::PhantomData,
  mem::size_of,
  num::NonZeroUsize,
  ptr::{
    copy_nonoverlapping, from_mut, from_ref, null_mut, with_exposed_provenance,
    with_exposed_provenance_mut, write_unaligned,
  },
};

use rejs_core::Value;

use crate::{
  header::{CELL_KIND_CAP, CellKind, Color, GcHeader, HEADER_SIZE},
  nursery::{Nursery, OldSpace},
};

/// Low 48 bits of a heap-tagged `Value`.
pub(crate) const ADDR_MASK: u64 = 0x0000_FFFF_FFFF_FFFF;

const _: () = assert!(size_of::<GcPtr<u8>>() == 8);
const _: () = assert!(size_of::<Option<GcPtr<u8>>>() == 8);

/// One copied nursery cell awaiting its field scan.
pub(crate) struct Moved {
  pub src: *mut GcHeader,
  pub dst: *mut GcHeader,
  pub word: u64,
}

/// State shared by every [`Tracer`] call made during one collection.
pub(crate) struct TraceCtx {
  pub nursery: *const Nursery,
  pub old: *mut OldSpace,
  pub op_table: *const CellOpsTable,
  pub queue: Vec<Moved>,
  pub src: *mut GcHeader,
  pub dst: *mut GcHeader,
  pub moved_count: usize,
  pub moved_byte: usize,
  pub byte_len: usize,
}

impl TraceCtx {
  pub(crate) fn new(nursery: &Nursery, old: &mut OldSpace, op_table: &CellOpsTable) -> Self {
    Self {
      nursery: from_ref(nursery),
      old: from_mut(old),
      op_table: from_ref(op_table),
      queue: Vec::new(),
      src: null_mut(),
      dst: null_mut(),
      moved_count: 0,
      moved_byte: 0,
      byte_len: 0,
    }
  }
}

/// Root and field visitor.
///
/// The visitor is deliberately lifetime-free so `#[derive(GcTrace)]` can name
/// it as `Tracer` in its generated impl. All access goes through the raw
/// context pointer that lives for one collection.
pub struct Tracer {
  ctx: *mut TraceCtx,
}

impl Tracer {
  pub(crate) fn new(ctx: &mut TraceCtx) -> Self {
    Self { ctx: from_mut(ctx) }
  }

  /// Relocates one root slot in place.
  #[inline]
  pub fn trace_value_slot(&mut self, slot: &mut Value) {
    if let Some(relocated) = self.relocate_value(*slot) {
      *slot = relocated;
    }
  }

  /// Relocates every slot in a mutable root slice.
  #[inline]
  pub fn trace_slice(&mut self, slot_li: &mut [Value]) {
    for slot in slot_li {
      self.trace_value_slot(slot);
    }
  }

  /// Relocates a value stored in a traced object field.
  #[inline]
  pub fn trace_value(&mut self, value: &Value) {
    let Some(relocated) = self.relocate_value(*value) else {
      return;
    };
    let slot = from_ref(value).expose_provenance();
    self.write_object_slot(slot, relocated.to_bits());
  }

  /// Relocates a mutable root pointer slot in place.
  #[inline]
  pub fn trace_ptr_slot<T>(&mut self, slot: &mut GcPtr<T>) {
    let addr = slot.addr();
    let relocated = self.relocate_addr(addr);
    if relocated != addr {
      slot.set_addr(relocated);
    }
  }

  /// Relocates a pointer stored in a traced object field.
  #[inline]
  pub fn trace_ptr<T>(&mut self, slot: &GcPtr<T>) {
    let addr = slot.addr();
    let relocated = self.relocate_addr(addr);
    if relocated != addr {
      let slot_addr = from_ref(slot).expose_provenance();
      self.write_object_slot(slot_addr, relocated);
    }
  }

  /// Scans all copied cells and installs their forwarding headers.
  pub(crate) fn drain(&mut self) {
    // SAFETY: the context outlives this visitor and is not aliased here.
    while let Some(moved) = unsafe { &mut *self.ctx }.queue.pop() {
      // SAFETY: `moved.src` still points into the live nursery region and no
      // shared reference to it exists between queue entries.
      unsafe { moved.src.write(GcHeader::from_raw(moved.word)) };
      {
        // SAFETY: the context outlives this visitor and is not aliased here.
        let ctx = unsafe { &mut *self.ctx };
        ctx.src = moved.src;
        ctx.dst = moved.dst;
        ctx.byte_len = GcHeader::byte_len_of(moved.word) as usize;
      }
      let kind = GcHeader::from_raw(moved.word).kind();
      // SAFETY: the table pointer is valid for the collection and `kind` is a
      // valid discriminant below `CELL_KIND_CAP`.
      let cell_op = unsafe { (*(*self.ctx).op_table).get(kind) };
      (cell_op.trace)(moved.src, self);
      // SAFETY: object tracing has returned, so no shared reference to the
      // nursery copy is alive; restore its forwarding header.
      unsafe { moved.src.write(GcHeader::forwarded(moved.dst)) };
    }
    // SAFETY: the context is still live for this collection.
    let ctx = unsafe { &mut *self.ctx };
    ctx.src = null_mut();
    ctx.dst = null_mut();
  }

  /// Returns the promoted value when `value` points into the nursery.
  ///
  /// This form leaves the caller in charge of the destination slot, which lets
  /// the handle stack update a `Cell<Value>` without forming a mutable
  /// reference to the page.
  #[inline]
  pub fn relocate_value(&mut self, value: Value) -> Option<Value> {
    if !value.is_heap_ptr() {
      return None;
    }
    let tag = value.heap_tag().expect("heap pointer carries a heap tag");
    let addr = (value.to_bits() & ADDR_MASK) as usize;
    let relocated = self.relocate_addr(addr);
    if relocated == addr {
      return None;
    }
    let target = with_exposed_provenance::<u8>(relocated);
    Some(Value::from_heap_ptr(target, tag))
  }

  #[inline]
  fn write_object_slot<T>(&mut self, slot_addr: usize, value: T) {
    // SAFETY: only the collector mutates the context, and the current cell is
    // being traced through this visitor.
    let ctx = unsafe { &mut *self.ctx };
    if ctx.src.is_null() || ctx.dst.is_null() {
      panic!("object field traced outside a copied-cell scan");
    }
    let src_addr = ctx.src.expose_provenance();
    let offset = slot_addr.wrapping_sub(src_addr);
    debug_assert!(offset < ctx.byte_len);
    // SAFETY: `offset` points at the same aligned field in the destination
    // copy; `write_unaligned` does not require the destination pointer to be
    // dereferenceable as a reference.
    unsafe {
      let dst_slot = with_exposed_provenance_mut::<T>(ctx.dst.expose_provenance() + offset);
      write_unaligned(dst_slot, value);
    }
  }

  fn relocate_addr(&mut self, addr: usize) -> usize {
    // SAFETY: the context lives for this collection and is accessed only by
    // the collector on this single thread.
    let ctx = unsafe { &mut *self.ctx };
    // SAFETY: the nursery pointer is valid for the whole collection.
    let nursery = unsafe { &*ctx.nursery };
    if !nursery.contains_addr(addr) {
      return addr;
    }
    if !ctx.src.is_null() && addr == ctx.src.expose_provenance() {
      return ctx.dst.expose_provenance();
    }
    let src = with_exposed_provenance_mut::<GcHeader>(addr);
    // SAFETY: `addr` is an eight-byte-aligned live nursery cell.
    let word = unsafe { src.read().raw() };
    if word & 1 == 1 {
      return (word & !1) as usize;
    }
    let byte_len = GcHeader::byte_len_of(word) as usize;
    if byte_len < HEADER_SIZE || byte_len & 7 != 0 {
      panic!("corrupted nursery cell header during collection");
    }
    // SAFETY: promotion ignores the configured memory limit but still returns
    // a valid, eight-byte-aligned old-space region.
    let dst = unsafe { (*ctx.old).alloc_promote(byte_len) };
    // SAFETY: source and destination are distinct live regions of at least
    // `byte_len` bytes.
    unsafe {
      copy_nonoverlapping(src.cast::<u8>(), dst.cast::<u8>(), byte_len);
      let dst_header = &mut *dst;
      dst_header.set_old();
      dst_header.set_color(Color::Gray);
      src.write(GcHeader::forwarded(dst));
    }
    ctx.queue.push(Moved { src, dst, word });
    ctx.moved_count += 1;
    ctx.moved_byte += byte_len;
    dst.expose_provenance()
  }
}

/// Static tracing and finalization callbacks for one [`CellKind`].
#[derive(Clone, Copy)]
pub struct CellOps {
  /// Visits every GC pointer stored by the cell.
  ///
  /// During minor collection the callback runs on the nursery copy and must
  /// treat both the header and the object as immutable; the visitor writes
  /// relocated fields into the destination copy.
  pub trace: fn(*mut GcHeader, &mut Tracer),
  /// Optional destructor; the old-space collector invokes it before reclaiming
  /// the cell memory.
  pub finalize: Option<fn(*mut GcHeader)>,
}

impl CellOps {
  /// Placeholder used for kinds that were never registered.
  pub const UNREGISTERED: Self = Self {
    trace: trace_unregistered,
    finalize: None,
  };
}

impl Debug for CellOps {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    f.debug_struct("CellOps")
      .field("trace", &(self.trace as usize))
      .field("finalize", &self.finalize.map(|f| f as usize))
      .finish()
  }
}

fn trace_unregistered(_header: *mut GcHeader, _tracer: &mut Tracer) {
  panic!("trace called for an unregistered CellKind");
}

/// Fixed table indexed by `CellKind as u8`.
#[derive(Clone, Copy)]
pub struct CellOpsTable {
  op_li: [CellOps; CELL_KIND_CAP],
}

impl CellOpsTable {
  pub const fn new() -> Self {
    Self {
      op_li: [CellOps::UNREGISTERED; CELL_KIND_CAP],
    }
  }

  /// Installs the callbacks for one kind.
  pub fn register(&mut self, kind: CellKind, cell_op: CellOps) {
    debug_assert!(kind != CellKind::Unset, "Unset has no dispatch entry");
    self.op_li[kind as usize] = cell_op;
  }

  /// Returns the callbacks registered for `kind`.
  #[inline]
  pub fn get(&self, kind: CellKind) -> CellOps {
    self.op_li[kind as usize]
  }
}

impl Default for CellOpsTable {
  fn default() -> Self {
    Self::new()
  }
}

/// Eight-byte pointer to a GC cell.
///
/// `Option<GcPtr<T>>` stays eight bytes wide because the pointer is non-null.
#[repr(transparent)]
pub struct GcPtr<T> {
  addr: NonZeroUsize,
  _marker: PhantomData<fn() -> T>,
}

impl<T> GcPtr<T> {
  /// Wraps a non-null, eight-byte-aligned heap pointer.
  pub fn from_ptr(ptr: *mut T) -> Self {
    let addr = ptr.expose_provenance();
    Self::from_addr(addr)
  }

  /// Wraps a non-null, eight-byte-aligned heap address.
  pub fn from_addr(addr: usize) -> Self {
    debug_assert_eq!(addr & 7, 0, "GC pointers are eight-byte aligned");
    let addr = NonZeroUsize::new(addr).expect("GC pointers are never null");
    Self {
      addr,
      _marker: PhantomData,
    }
  }

  /// Returns the raw cell address.
  #[inline]
  pub const fn addr(self) -> usize {
    self.addr.get()
  }

  /// Decodes the pointer carried by this value.
  #[inline]
  pub fn as_ptr(self) -> *mut T {
    with_exposed_provenance_mut(self.addr.get())
  }

  #[inline]
  pub(crate) fn set_addr(&mut self, addr: usize) {
    debug_assert_eq!(addr & 7, 0, "GC pointers are eight-byte aligned");
    self.addr = NonZeroUsize::new(addr).expect("GC pointers are never null");
  }
}

impl<T> Clone for GcPtr<T> {
  #[inline]
  fn clone(&self) -> Self {
    *self
  }
}

impl<T> Copy for GcPtr<T> {}

impl<T> Debug for GcPtr<T> {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    write!(f, "GcPtr(0x{:x})", self.addr)
  }
}

/// Static, zero-vtable tracing method generated by `#[derive(GcTrace)]`.
pub trait GcTrace {
  /// Visits every GC pointer reachable from this value.
  fn trace(&self, tracer: &mut Tracer);
}

impl GcTrace for Value {
  #[inline]
  fn trace(&self, tracer: &mut Tracer) {
    tracer.trace_value(self);
  }
}

impl<T> GcTrace for GcPtr<T> {
  #[inline]
  fn trace(&self, tracer: &mut Tracer) {
    tracer.trace_ptr(self);
  }
}

impl<T> GcTrace for Option<GcPtr<T>> {
  #[inline]
  fn trace(&self, tracer: &mut Tracer) {
    if let Some(ptr) = self {
      ptr.trace(tracer);
    }
  }
}
