//! Building a layout's entry blocks one entry at a time.
//!
//! This module owns the allocation protocol that lets a one-pass stream of
//! unknown length admit its entries straight into the storage they are
//! retained in (ADR-0015, flyingrobots/keep#448). Entries fill one open
//! block whose capacity doubles from 4 up to 1,024. A block that reaches
//! 1,024 entries moves into the block index as a fixed-size array behind a
//! thin pointer, without a copy, and is never touched again. The index
//! doubles from 4 slots. At finish the last block and the index are each
//! copied once into exact allocations, so the completed layout holds no
//! slack.
//!
//! # Transient bound
//!
//! Working memory is the bytes this protocol allocates and frees before the
//! layout is complete; it is independent of the entry count. With 48-byte
//! entries and 16-byte index slots, these are the only transient buffers:
//!
//! 1. **In-block growth.** At a doubling the old and new block buffers are
//!    live together. The largest old buffer is 512 entries, 24,576 bytes.
//!    A block that fills is retained, so only the last block's buffer can
//!    also be transient: at most 1,024 entries, 49,152 bytes, until it is
//!    compacted.
//! 2. **Index growth.** The old and new index buffers are live together.
//!    At the protocol maximum of 1,048,576 entries the index reaches 1,024
//!    slots, so the largest old buffer is 512 slots, 8,192 bytes.
//! 3. **Final compaction.** The last block (at most 49,152 bytes) and then
//!    the index (at most 1,024 slots, 16,384 bytes) are copied into exact
//!    allocations while their old buffers are live.
//!
//! Summing every term, `24,576 + 8,192 + 65,536 = 98,304` bytes bounds the
//! working memory of any build up to the protocol maximum. Not every term
//! can be live at once. The owner's exhaustive model of this protocol, over
//! every count from 0 to 1,048,576, finds the tight worst case of 90,112
//! bytes: a last block of 513 to 1,023 entries doubling from 512 to 1,024
//! (73,728 bytes) while the index holds a 1,024-slot buffer it will compact
//! (16,384 bytes), first at 525,825 entries and last at 1,047,551. The
//! maximum layout of 1,048,576 entries reaches only 45,056 bytes.
//! `tests/layout_entry_blocks_memory.rs` measures both figures.
//!
//! Retained memory is `48 × N + 16 × ⌈N / 1,024⌉` bytes. Growth always
//! requests an exact capacity, so the schedule does not depend on the
//! standard library's amortized growth policy. Every reservation is
//! fallible and reported as [`TryReserveError`]; none aborts.

use std::collections::TryReserveError;

use super::LayoutEntry;
use super::layout_entry_blocks::{BLOCK_ENTRIES, BlockSlot, FullBlock, LayoutEntryBlocks};

/// Capacity of a new open block and of a new index.
const FIRST_CAPACITY: usize = 4;

/// Entry blocks under construction: sealed full blocks and one open block.
///
/// Every sealed slot holds a full block of exactly [`BLOCK_ENTRIES`]
/// entries, and the open block holds fewer.
#[derive(Debug, Default)]
pub(super) struct LayoutEntryBlockBuilder {
    sealed: Vec<BlockSlot>,
    open: Vec<LayoutEntry>,
}

impl LayoutEntryBlockBuilder {
    /// Starts an empty build. This does not allocate.
    pub(super) const fn new() -> Self {
        Self {
            sealed: Vec::new(),
            open: Vec::new(),
        }
    }

    /// Appends `entry` after every entry already pushed.
    ///
    /// # Errors
    ///
    /// Returns the allocator's refusal when the open block or the index
    /// cannot grow. The entry is then not stored, and the stored entries are
    /// unchanged.
    pub(super) fn push(&mut self, entry: LayoutEntry) -> Result<(), TryReserveError> {
        self.reserve_next()?;
        self.open.push(entry);
        if self.open.len() == BLOCK_ENTRIES {
            self.seal()?;
        }
        Ok(())
    }

    /// Moves the full open block into its reserved index slot without a
    /// copy: its length equals its capacity, so boxing it and narrowing it
    /// to a fixed-size array reuse its allocation.
    fn seal(&mut self) -> Result<(), TryReserveError> {
        let open = std::mem::take(&mut self.open).into_boxed_slice();
        match FullBlock::try_from(open) {
            Ok(block) => {
                self.sealed.push(BlockSlot::full(block));
                Ok(())
            }
            // Unreachable: `push` seals at exactly `BLOCK_ENTRIES` entries.
            // Refuse rather than store a block of the wrong length.
            Err(open) => {
                self.open = open.into_vec();
                Vec::<u8>::new().try_reserve_exact(usize::MAX)
            }
        }
    }

    /// Makes room for the next entry, so the next [`push`](Self::push)
    /// cannot allocate. Calling it again before that push does nothing.
    ///
    /// When the next entry fills its block, the index slot that block will
    /// move into is reserved too.
    ///
    /// # Errors
    ///
    /// Returns the allocator's refusal; the stored entries are then unchanged.
    pub(super) fn reserve_next(&mut self) -> Result<(), TryReserveError> {
        if self.open.len() == self.open.capacity() {
            let doubled = self.open.capacity().saturating_mul(2);
            let target = doubled.clamp(FIRST_CAPACITY, BLOCK_ENTRIES);
            reserve_exactly(&mut self.open, target)?;
        }
        if self.open.len().saturating_add(1) == BLOCK_ENTRIES {
            reserve_slot(&mut self.sealed)?;
        }
        Ok(())
    }

    /// Completes the build: compacts the last block, then the index.
    ///
    /// # Errors
    ///
    /// Returns the allocator's refusal when a compaction or the last
    /// block's index slot cannot be allocated.
    pub(super) fn finish(mut self) -> Result<LayoutEntryBlocks, TryReserveError> {
        let tail = exact(std::mem::take(&mut self.open))?;
        if let Some(first) = tail.first() {
            reserve_slot(&mut self.sealed)?;
            self.sealed.push(BlockSlot::partial(first.offset()));
        }
        let full = self
            .sealed
            .len()
            .saturating_sub(usize::from(!tail.is_empty()));
        // The entries are allocated, so their count fits in `usize`.
        let len = full
            .saturating_mul(BLOCK_ENTRIES)
            .saturating_add(tail.len());
        Ok(LayoutEntryBlocks::from_built(
            exact(self.sealed)?,
            tail,
            len,
        ))
    }
}

/// Grows `list` to exactly `target` slots of capacity.
fn reserve_exactly<T>(list: &mut Vec<T>, target: usize) -> Result<(), TryReserveError> {
    reservation_fault::check()?;
    list.try_reserve_exact(target.saturating_sub(list.len()))
}

/// Ensures the index has room for one more block, doubling from 4 slots.
fn reserve_slot(index: &mut Vec<BlockSlot>) -> Result<(), TryReserveError> {
    if index.len() < index.capacity() {
        return Ok(());
    }
    let target = index.capacity().saturating_mul(2).max(FIRST_CAPACITY);
    reserve_exactly(index, target)
}

/// Returns `list` without slack, copying it once into an exact allocation
/// when it has any. The old and new buffers are live together during the
/// copy; the old one is freed when it returns.
fn exact<T>(list: Vec<T>) -> Result<Box<[T]>, TryReserveError> {
    if list.len() == list.capacity() {
        return Ok(list.into_boxed_slice());
    }
    let mut exact = Vec::new();
    reserve_exactly(&mut exact, list.len())?;
    exact.extend(list);
    Ok(exact.into_boxed_slice())
}

/// Outside unit tests no reservation is refused artificially.
#[cfg(not(test))]
mod reservation_fault {
    use std::collections::TryReserveError;

    #[allow(
        clippy::unnecessary_wraps,
        reason = "the unit-test build refuses through the same signature"
    )]
    #[inline]
    pub(super) const fn check() -> Result<(), TryReserveError> {
        Ok(())
    }
}

#[cfg(test)]
#[path = "layout_entry_block_reservation_fault.rs"]
pub(super) mod reservation_fault;

#[cfg(test)]
#[path = "layout_entry_block_builder_tests.rs"]
mod tests;
