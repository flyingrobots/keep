//! This module owns the `GlobalAlloc` wrapper that records heap events.

use std::alloc::{GlobalAlloc, Layout, System};

use crate::allocation_event::AllocationEvent;
use crate::event_log;

/// A global allocator that forwards to [`System`] and records each
/// allocation, free and reallocation made by the measuring thread.
///
/// Linking this crate installs it; consumers never construct it. The
/// recording path never allocates, locks or calls user code: it reads a
/// thread-local flag and, when set, writes one preallocated log slot.
/// Failed allocations (null returns) are not recorded, because no block
/// came to exist.
#[derive(Debug)]
pub struct MeteredAllocator(());

impl MeteredAllocator {
    pub(super) const fn new() -> Self {
        Self(())
    }
}

/// The address of `pointer`, for the event log. Addresses are compared,
/// never dereferenced.
fn address(pointer: *mut u8) -> usize {
    pointer.addr()
}

// SAFETY: every method forwards its arguments unchanged to `System`, which
// implements `GlobalAlloc` correctly, and returns `System`'s result
// unchanged. Recording writes only to the preallocated event log and never
// re-enters the allocator, so the `GlobalAlloc` contract (no unwinding, no
// allocation-dependent reentrancy, layout fidelity) is `System`'s.
unsafe impl GlobalAlloc for MeteredAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller upholds `GlobalAlloc::alloc`'s contract for
        // `layout`, which is passed through unchanged.
        let block = unsafe { System.alloc(layout) };
        if !block.is_null() {
            event_log::record(
                AllocationEvent::Allocated {
                    address: address(block),
                    size: layout.size(),
                }
                .encode(),
            );
        }
        block
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: as for `alloc`; the caller's contract is passed through.
        let block = unsafe { System.alloc_zeroed(layout) };
        if !block.is_null() {
            event_log::record(
                AllocationEvent::Allocated {
                    address: address(block),
                    size: layout.size(),
                }
                .encode(),
            );
        }
        block
    }

    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        event_log::record(
            AllocationEvent::Freed {
                address: address(block),
                size: layout.size(),
            }
            .encode(),
        );
        // SAFETY: the caller guarantees `block` was allocated by this
        // allocator, which means by `System`, with `layout`.
        unsafe { System.dealloc(block, layout) }
    }

    unsafe fn realloc(&self, block: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: the caller upholds `GlobalAlloc::realloc`'s contract for
        // `block`, `layout` and `new_size`, passed through unchanged.
        let moved = unsafe { System.realloc(block, layout, new_size) };
        if !moved.is_null() {
            // On failure the old block is untouched and still owned by the
            // caller, so nothing is recorded.
            event_log::record(
                AllocationEvent::Reallocated {
                    old_address: address(block),
                    old_size: layout.size(),
                    new_address: address(moved),
                    new_size,
                }
                .encode(),
            );
        }
        moved
    }
}
