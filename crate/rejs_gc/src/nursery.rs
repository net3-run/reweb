//! Bump-pointer nursery, promotion target and operating-system reservations.
//!
//! The nursery is one linear region. `alloc_fast` only compares the bumped
//! cursor with the end pointer, so the common path is a handful of
//! instructions. Large objects bypass the nursery and are placed directly in
//! the old space.

use core::{
  cell::Cell,
  ptr::{NonNull, with_exposed_provenance_mut},
};

use crate::{
  error::{Error, Result},
  header::{GcHeader, HEADER_SIZE},
};

/// Default nursery capacity in bytes.
pub const NURSERY_SIZE_DEFAULT: usize = 2 * 1024 * 1024;

/// Largest configurable nursery capacity in bytes.
pub const NURSERY_SIZE_MAX: usize = 4 * 1024 * 1024;

/// Nursery capacity used under Miri; the interpreter is too slow for 2 MiB.
#[cfg(miri)]
pub const NURSERY_SIZE_MIRI: usize = 64 * 1024;

/// Objects strictly larger than this threshold go straight to the old space.
pub const LARGE_OBJECT_THRESHOLD: usize = 32 * 1024;

/// Preferred old-space segment size for promotions.
const OLD_SEGMENT_SIZE: usize = 256 * 1024;

/// Every managed address must fit the 48-bit payload of `rejs_core::Value`.
const MAX_ADDRESS: u64 = 1 << 48;

/// A page-aligned virtual-memory reservation.
struct Region {
  ptr: NonNull<u8>,
  len: usize,
}

impl Region {
  fn reserve(len: usize) -> Result<Self> {
    debug_assert!(len > 0);
    let ptr = platform::reserve(len)?;
    let addr = ptr.as_ptr().expose_provenance() as u64;
    if addr >= MAX_ADDRESS || len as u64 > MAX_ADDRESS - addr {
      platform::release(ptr, len);
      return Err(Error::AddressRange);
    }
    Ok(Self { ptr, len })
  }

  #[inline]
  fn as_ptr(&self) -> *mut u8 {
    self.ptr.as_ptr()
  }

  #[inline]
  fn cell_at(&self, offset: usize) -> *mut GcHeader {
    debug_assert_eq!(offset & 7, 0);
    with_exposed_provenance_mut(self.as_ptr().expose_provenance() + offset)
  }

  #[inline]
  fn len(&self) -> usize {
    self.len
  }
}

impl Drop for Region {
  fn drop(&mut self) {
    platform::release(self.ptr, self.len);
  }
}

#[cfg(all(unix, not(miri), target_os = "macos"))]
const MAP_ANON_FLAG: libc::c_int = libc::MAP_ANON;

#[cfg(all(unix, not(miri), not(target_os = "macos")))]
const MAP_ANON_FLAG: libc::c_int = libc::MAP_ANONYMOUS;

#[cfg(all(unix, not(miri)))]
mod platform {
  use core::ptr;

  use super::{Error, MAP_ANON_FLAG, NonNull, Result};

  pub fn reserve(len: usize) -> Result<NonNull<u8>> {
    // SAFETY: an anonymous private mapping has no aliasing obligation and the
    // returned pointer is only used for `len` bytes.
    let raw = unsafe {
      libc::mmap(
        ptr::null_mut(),
        len,
        libc::PROT_READ | libc::PROT_WRITE,
        libc::MAP_PRIVATE | MAP_ANON_FLAG,
        -1,
        0,
      )
    };
    if raw == libc::MAP_FAILED {
      return Err(Error::Allocation);
    }
    NonNull::new(raw.cast::<u8>()).ok_or(Error::Allocation)
  }

  pub fn release(ptr: NonNull<u8>, len: usize) {
    // SAFETY: the pointer and length came from the matching `mmap` call.
    unsafe {
      libc::munmap(ptr.as_ptr().cast(), len);
    }
  }
}

#[cfg(all(windows, not(miri)))]
mod platform {
  use core::{ffi::c_void, ptr::null_mut};

  use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc, VirtualFree,
  };

  use super::{Error, NonNull, Result};

  pub fn reserve(len: usize) -> Result<NonNull<u8>> {
    // SAFETY: a fresh private commit has no aliasing obligation and the
    // returned pointer is only used for `len` bytes.
    let raw = unsafe {
      VirtualAlloc(
        null_mut::<c_void>(),
        len,
        MEM_COMMIT | MEM_RESERVE,
        PAGE_READWRITE,
      )
    };
    NonNull::new(raw.cast::<u8>()).ok_or(Error::Allocation)
  }

  pub fn release(ptr: NonNull<u8>, _len: usize) {
    // SAFETY: the pointer came from the matching `VirtualAlloc` call.
    unsafe {
      VirtualFree(ptr.as_ptr().cast(), 0, MEM_RELEASE);
    }
  }
}

#[cfg(any(miri, all(not(unix), not(windows))))]
mod platform {
  use core::alloc::Layout;
  use std::alloc::{alloc, dealloc};

  use super::{Error, NonNull, Result};

  fn layout(len: usize) -> Result<Layout> {
    Layout::from_size_align(len, 8).map_err(|_| Error::Allocation)
  }

  pub fn reserve(len: usize) -> Result<NonNull<u8>> {
    let layout = layout(len)?;
    // SAFETY: `len` is non-zero and the layout is valid.
    let raw = unsafe { alloc(layout) };
    NonNull::new(raw).ok_or(Error::Allocation)
  }

  pub fn release(ptr: NonNull<u8>, len: usize) {
    let layout = layout(len).expect("region layout is always valid");
    // SAFETY: the allocation used the same layout in `reserve`.
    unsafe {
      dealloc(ptr.as_ptr(), layout);
    }
  }
}

/// Linear bump-pointer allocation region for short-lived cells.
pub struct Nursery {
  region: Region,
  cursor: Cell<usize>,
}

impl Nursery {
  /// Creates the default 2 MiB nursery.
  pub fn new() -> Result<Self> {
    Self::with_capacity(NURSERY_SIZE_DEFAULT)
  }

  /// Creates a nursery of at most [`NURSERY_SIZE_MAX`] bytes.
  pub fn with_capacity(size: usize) -> Result<Self> {
    let size = size & !7;
    if size == 0 {
      return Err(Error::InvalidSize {
        size,
        max: NURSERY_SIZE_MAX,
      });
    }
    #[cfg(miri)]
    let size = size.min(NURSERY_SIZE_MIRI);
    #[cfg(not(miri))]
    if size > NURSERY_SIZE_MAX {
      return Err(Error::InvalidSize {
        size,
        max: NURSERY_SIZE_MAX,
      });
    }
    let region = Region::reserve(size)?;
    Ok(Self {
      region,
      cursor: Cell::new(0),
    })
  }

  /// Allocates `size` bytes, which must be eight-byte aligned.
  ///
  /// Returns `None` when the request is a large object or the current region
  /// is exhausted, in which case the caller uses the slow path.
  #[inline]
  pub fn alloc_fast(&self, size: usize) -> Option<*mut GcHeader> {
    if size < HEADER_SIZE
      || size & 7 != 0
      || size > LARGE_OBJECT_THRESHOLD
      || size > self.region.len()
    {
      return None;
    }
    let cursor = self.cursor.get();
    let next = cursor + size;
    if next > self.region.len() {
      return None;
    }
    self.cursor.set(next);
    // SAFETY: `cursor + size <= len` and the region is at least eight-byte
    // aligned, so the cell header is aligned and in bounds.
    Some(self.region.cell_at(cursor))
  }

  /// Whether `addr` lies inside the nursery.
  ///
  /// The wrapping subtraction also handles addresses below the region start
  /// without relying on the size being a power of two.
  #[inline]
  pub fn contains_addr(&self, addr: usize) -> bool {
    addr.wrapping_sub(self.start_addr()) < self.region.len()
  }

  /// Base address of the nursery.
  #[inline]
  pub fn start_addr(&self) -> usize {
    self.region.as_ptr().expose_provenance()
  }

  /// Drops every young cell in O(1).
  #[inline]
  pub fn reset(&self) {
    self.cursor.set(0);
  }

  /// Bytes handed out since the last reset.
  #[inline]
  pub fn used(&self) -> usize {
    self.cursor.get()
  }

  /// Configured capacity in bytes.
  #[inline]
  pub fn capacity(&self) -> usize {
    self.region.len()
  }

  /// Whether no allocation happened since the last reset.
  #[inline]
  pub fn is_empty(&self) -> bool {
    self.cursor.get() == 0
  }
}

#[inline]
fn checked_cell_size(size: usize) -> Option<usize> {
  size.max(HEADER_SIZE).checked_add(7).map(|value| value & !7)
}

struct OldSegment {
  region: Region,
  used: usize,
}

/// Bump allocator for promoted and large cells.
///
/// Card 007 replaces this minimal old space with size-segregated segments,
/// card tables and block-offset tables. Until then a segment-per-growth policy
/// is enough to prove promotion and large-object routing.
pub struct OldSpace {
  seg_li: Vec<OldSegment>,
  used: usize,
  limit: usize,
}

impl OldSpace {
  pub const fn new() -> Self {
    Self {
      seg_li: Vec::new(),
      used: 0,
      limit: usize::MAX,
    }
  }

  /// Allocates `size` bytes, honouring the configured memory limit.
  pub fn alloc(&mut self, size: usize, is_large: bool) -> Result<*mut GcHeader> {
    let Some(size) = checked_cell_size(size) else {
      return Err(Error::CellTooLarge { size });
    };
    if self.used > self.limit || size > self.limit - self.used {
      return Err(Error::MemoryLimit);
    }
    self.alloc_region(size, is_large)
  }

  /// Allocates a promoted cell even when the soft limit is exceeded.
  ///
  /// A minor collection must finish evacuating before it can report
  /// `MemoryLimit`, so promotion never stops halfway. A hard operating-system
  /// reservation failure aborts the process; it cannot be reported as a
  /// recoverable soft-limit error.
  pub fn alloc_promote(&mut self, size: usize) -> *mut GcHeader {
    let size = checked_cell_size(size).expect("promotion size fits a cell header");
    match self.alloc_region(size, false) {
      Ok(ptr) => ptr,
      Err(_) => panic!("old space exhausted while evacuating the nursery"),
    }
  }

  fn alloc_region(&mut self, size: usize, is_large: bool) -> Result<*mut GcHeader> {
    if !is_large
      && let Some(segment) = self.seg_li.last_mut()
      && size <= segment.region.len() - segment.used
    {
      // SAFETY: `segment.used + size <= segment.region.len()` and the region
      // base is eight-byte aligned.
      let ptr = segment.region.cell_at(segment.used);
      segment.used += size;
      self.used += size;
      return Ok(ptr);
    }
    let segment_len = if is_large {
      size
    } else {
      OLD_SEGMENT_SIZE.max(size)
    };
    let region = Region::reserve(segment_len)?;
    let ptr = region.cell_at(0);
    self.seg_li.push(OldSegment { region, used: size });
    self.used += size;
    Ok(ptr)
  }

  /// Total bytes allocated in old-space segments.
  #[inline]
  pub fn used(&self) -> usize {
    self.used
  }

  /// Current soft memory limit.
  #[inline]
  pub fn limit(&self) -> usize {
    self.limit
  }

  /// Changes the soft memory limit checked by normal old-space allocation.
  #[inline]
  pub fn set_limit(&mut self, limit: usize) {
    self.limit = limit;
  }

  /// Whether the soft limit is currently exceeded.
  #[inline]
  pub fn is_over_limit(&self) -> bool {
    self.used > self.limit
  }
}

impl Default for OldSpace {
  fn default() -> Self {
    Self::new()
  }
}

/// Accounting for one minor collection.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct MinorStat {
  /// Number of cells promoted to the old space.
  pub promoted: usize,
  /// Bytes promoted to the old space.
  pub promoted_byte: usize,
  /// Bytes that were handed out by the nursery before the collection.
  pub nursery_byte: usize,
  /// Old-space occupancy after the collection.
  pub old_byte: usize,
  /// Whether old-space occupancy exceeded the configured soft limit.
  pub over_limit: bool,
}

const _: () = assert!(NURSERY_SIZE_DEFAULT <= NURSERY_SIZE_MAX);
