//! Immovable handle pages, persistent slots and the decoupled root hook.

use core::{array::from_fn, cell::Cell};

use rejs_core::Value;

use crate::{Heap, cell::Tracer};

/// Values per fixed handle page.
pub const HANDLE_PAGE_SIZE: usize = 512;

/// Stable index of one value inside the handle stack.
///
/// A handle is valid only while the [`HandleScope`] that produced it is alive;
/// exiting the scope recycles its slot. Use a [`PersistentId`] for a root that
/// must outlive a scope.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Handle {
  page: u32,
  slot: u16,
}

impl Handle {
  /// Page index of the slot.
  #[inline]
  pub const fn page(self) -> u32 {
    self.page
  }

  /// Slot index inside the page.
  #[inline]
  pub const fn slot(self) -> u16 {
    self.slot
  }
}

/// Stack of roots backed by fixed-size pages.
///
/// Pages are individually boxed and never reallocated, so a native `RejsVal`
/// or a Rust `Handle` keeps referring to the same slot while the stack grows.
pub struct HandleStack {
  page_li: Vec<Box<[Cell<Value>; HANDLE_PAGE_SIZE]>>,
  used: Cell<usize>,
}

impl HandleStack {
  pub const fn new() -> Self {
    Self {
      page_li: Vec::new(),
      used: Cell::new(0),
    }
  }

  /// Pushes one root and returns its stable handle.
  pub fn push(&mut self, value: Value) -> Handle {
    let used = self.used.get();
    let page = used / HANDLE_PAGE_SIZE;
    let slot = used % HANDLE_PAGE_SIZE;
    if page == self.page_li.len() {
      self
        .page_li
        .push(Box::new(from_fn(|_| Cell::new(Value::EMPTY))));
    }
    let cell = &self.page_li[page][slot];
    cell.set(value);
    self.used.set(used + 1);
    Handle {
      page: page as u32,
      slot: slot as u16,
    }
  }

  /// Pops every slot above `used`; never grows the stack.
  #[inline]
  pub fn truncate(&mut self, used: usize) {
    if self.used.get() > used {
      self.used.set(used);
    }
  }

  /// Reads the value stored in `handle`.
  #[inline]
  pub fn get(&self, handle: Handle) -> Value {
    self.page_li[handle.page as usize][handle.slot as usize].get()
  }

  /// Address of the slot backing `handle`.
  #[inline]
  pub fn slot_ptr(&self, handle: Handle) -> *mut Value {
    self.page_li[handle.page as usize][handle.slot as usize].as_ptr()
  }

  /// Number of live handles.
  #[inline]
  pub fn used(&self) -> usize {
    self.used.get()
  }

  /// Whether no handle is live.
  #[inline]
  pub fn is_empty(&self) -> bool {
    self.used.get() == 0
  }

  /// Number of allocated pages.
  #[inline]
  pub fn page_count(&self) -> usize {
    self.page_li.len()
  }

  pub(crate) fn trace(&self, tracer: &mut Tracer) {
    let mut remaining = self.used.get();
    for page in &self.page_li {
      let count = remaining.min(HANDLE_PAGE_SIZE);
      for cell in &page[..count] {
        // `Cell` keeps every slot pointer valid across this in-place update.
        if let Some(relocated) = tracer.relocate_value(cell.get()) {
          cell.set(relocated);
        }
      }
      remaining -= count;
      if remaining == 0 {
        break;
      }
    }
  }
}

impl Default for HandleStack {
  fn default() -> Self {
    Self::new()
  }
}

const NO_FREE: u32 = u32::MAX;

/// Generation-tagged persistent handle.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PersistentId {
  index: u32,
  generation: u32,
}

impl PersistentId {
  /// Slot index.
  #[inline]
  pub const fn index(self) -> u32 {
    self.index
  }

  /// Generation that guards against ABA reuse.
  #[inline]
  pub const fn generation(self) -> u32 {
    self.generation
  }
}

#[derive(Clone, Copy)]
struct PersistentSlot {
  value: Value,
  generation: u32,
  next_free: u32,
  live: bool,
}

/// Persistent roots with 32-bit generation tags.
///
/// A freed slot is pushed onto a free list and its generation is advanced, so
/// a stale [`PersistentId`] can never observe or overwrite the next occupant.
pub struct PersistentTable {
  slot_li: Vec<PersistentSlot>,
  free_head: u32,
  live_count: usize,
}

impl PersistentTable {
  pub const fn new() -> Self {
    Self {
      slot_li: Vec::new(),
      free_head: NO_FREE,
      live_count: 0,
    }
  }

  /// Creates a strong persistent root.
  pub fn alloc(&mut self, value: Value) -> PersistentId {
    if self.free_head != NO_FREE {
      let index = self.free_head;
      let slot = &mut self.slot_li[index as usize];
      self.free_head = slot.next_free;
      slot.value = value;
      slot.live = true;
      self.live_count += 1;
      return PersistentId {
        index,
        generation: slot.generation,
      };
    }
    let index = self.slot_li.len() as u32;
    let generation = 1;
    self.slot_li.push(PersistentSlot {
      value,
      generation,
      next_free: NO_FREE,
      live: true,
    });
    self.live_count += 1;
    PersistentId { index, generation }
  }

  /// Releases a persistent root.
  pub fn free(&mut self, id: PersistentId) -> bool {
    let Some(index) = self.live_index(id) else {
      return false;
    };
    let slot = &mut self.slot_li[index];
    slot.value = Value::EMPTY;
    slot.live = false;
    slot.generation = next_generation(slot.generation);
    slot.next_free = self.free_head;
    self.free_head = index as u32;
    self.live_count -= 1;
    true
  }

  /// Reads a persistent root.
  #[inline]
  pub fn get(&self, id: PersistentId) -> Option<Value> {
    let index = self.live_index(id)?;
    Some(self.slot_li[index].value)
  }

  /// Replaces a persistent root.
  pub fn set(&mut self, id: PersistentId, value: Value) -> bool {
    let Some(index) = self.live_index(id) else {
      return false;
    };
    self.slot_li[index].value = value;
    true
  }

  /// Number of live persistent roots.
  #[inline]
  pub fn live_count(&self) -> usize {
    self.live_count
  }

  /// Whether the table holds no live root.
  #[inline]
  pub fn is_empty(&self) -> bool {
    self.live_count == 0
  }

  pub(crate) fn trace(&mut self, tracer: &mut Tracer) {
    for slot in &mut self.slot_li {
      if slot.live {
        tracer.trace_value_slot(&mut slot.value);
      }
    }
  }

  #[inline]
  fn live_index(&self, id: PersistentId) -> Option<usize> {
    let slot = self.slot_li.get(id.index as usize)?;
    (slot.live && slot.generation == id.generation).then_some(id.index as usize)
  }
}

impl Default for PersistentTable {
  fn default() -> Self {
    Self::new()
  }
}

#[inline]
fn next_generation(generation: u32) -> u32 {
  let next = generation.wrapping_add(1);
  if next == 0 { 1 } else { next }
}

pub(crate) struct RootSet {
  pub handle: HandleStack,
  pub persistent: PersistentTable,
}

impl RootSet {
  pub(crate) const fn new() -> Self {
    Self {
      handle: HandleStack::new(),
      persistent: PersistentTable::new(),
    }
  }

  pub(crate) fn trace(&mut self, tracer: &mut Tracer) {
    self.handle.trace(tracer);
    self.persistent.trace(tracer);
  }
}

impl Default for RootSet {
  fn default() -> Self {
    Self::new()
  }
}

/// Pure function-pointer contract through which an upper layer publishes its
/// roots without making `rejs_gc` depend on `rejs_vm`.
#[derive(Clone, Copy)]
pub struct RootHook {
  /// Visits VM registers, shape prototype tables and symbol roots.
  pub scan_stack: fn(&mut Tracer, usize),
  /// Notifies the atom table that marking started (`true`) or sweeping began
  /// (`false`).
  pub sweep_atom: fn(bool, usize),
  /// Opaque pointer handed back to both callbacks.
  pub opaque: usize,
}

/// Scoped root region with O(1) watermark pop.
pub struct HandleScope<'h> {
  heap: &'h Heap,
  mark: usize,
  closed: Cell<bool>,
}

impl<'h> HandleScope<'h> {
  pub(crate) fn new(heap: &'h Heap, mark: usize) -> Self {
    Self {
      heap,
      mark,
      closed: Cell::new(false),
    }
  }

  /// Allocates one root in this scope.
  #[inline]
  pub fn alloc(&self, value: Value) -> Handle {
    self.heap.root.borrow_mut().handle.push(value)
  }

  /// Closes this scope and promotes one value into the parent scope.
  pub fn escape(self, value: Value) -> Handle {
    EscapeHandleScope::new(self).escape(value)
  }

  fn close(&self) {
    if !self.closed.replace(true) {
      self.heap.root.borrow_mut().handle.truncate(self.mark);
    }
  }
}

impl Drop for HandleScope<'_> {
  fn drop(&mut self) {
    self.close();
  }
}

/// Escape helper that closes an inner scope before publishing one handle.
pub struct EscapeHandleScope<'h> {
  scope: Option<HandleScope<'h>>,
}

impl<'h> EscapeHandleScope<'h> {
  pub fn new(scope: HandleScope<'h>) -> Self {
    Self { scope: Some(scope) }
  }

  /// Truncates the inner scope and allocates `value` in the parent scope.
  pub fn escape(mut self, value: Value) -> Handle {
    let scope = self.scope.take().expect("escape scope is consumed once");
    let heap = scope.heap;
    scope.close();
    heap.root.borrow_mut().handle.push(value)
  }
}

impl Drop for EscapeHandleScope<'_> {
  fn drop(&mut self) {
    if let Some(scope) = self.scope.take() {
      drop(scope);
    }
  }
}
