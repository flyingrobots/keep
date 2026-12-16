//! Retained storage of an admitted layout's entries in fixed-size blocks.
//!
//! This module owns how a completed layout holds its entries: blocks of
//! [`BLOCK_ENTRIES`] entries, every block full except the last, reached
//! through an index of one 16-byte slot per block. A full block is never
//! copied, so a layout of any length is built without a second live copy of
//! its entries (ADR-0015; the build and its transient bound are owned by
//! `layout_entry_block_builder`).
//!
//! Every block but the last holds exactly [`BLOCK_ENTRIES`] entries, so a
//! full block needs no length: its slot holds a thin pointer to a fixed-size
//! array beside the offset of its first entry. Range planning therefore
//! searches the contiguous slot keys without following a pointer, then one
//! block. A partial last block is held beside the index, and its slot keeps
//! only its key.
//!
//! Reads go through [`EntryBlocks`], a borrowed copy of the index, the tail
//! and the first block's slice, so a lookup does not first load the owning
//! structure, and a single-block layout is searched like a slice.
//!
//! Retained heap bytes are exactly `48 × N + 16 × ⌈N / 1,024⌉` for `N`
//! entries: the index and the last block hold no growth slack.

use super::LayoutEntry;
use crate::ChunkOffset;

/// Entries per block: 1,024 entries of 48 bytes is 48 KiB.
pub(super) const BLOCK_ENTRIES: usize = 1_024;
/// `BLOCK_ENTRIES` is `1 << BLOCK_SHIFT`, so a position splits into a block
/// number and an offset within it by shift and mask.
const BLOCK_SHIFT: u32 = 10;
const _: () = assert!(BLOCK_ENTRIES == 1 << BLOCK_SHIFT);

/// One full block, addressed by a thin pointer.
pub(super) type FullBlock = Box<[LayoutEntry; BLOCK_ENTRIES]>;

/// One index slot: a block's first offset and, for a full block, the block.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct BlockSlot {
    first_offset: ChunkOffset,
    full: Option<FullBlock>,
}

// The retained-metadata law charges 16 bytes per block.
const _: () = assert!(size_of::<BlockSlot>() == 16);

impl BlockSlot {
    /// The slot of a full block.
    pub(super) fn full(block: FullBlock) -> Self {
        let [first, ..] = &*block;
        Self {
            first_offset: first.offset(),
            full: Some(block),
        }
    }

    /// The slot of the partial last block, whose entries live beside the
    /// index.
    pub(super) const fn partial(first_offset: ChunkOffset) -> Self {
        Self {
            first_offset,
            full: None,
        }
    }
}

/// A completed layout's entries in canonical order, stored in blocks.
///
/// Invariant: every slot but the last holds a full block. The last slot
/// holds a full block exactly when `tail` is empty; otherwise `tail` holds
/// the last block's one to 1,023 entries. `len` is the total. Only the
/// builder constructs this, so equality of the blocks is equality of the
/// entry sequences.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct LayoutEntryBlocks {
    index: Box<[BlockSlot]>,
    tail: Box<[LayoutEntry]>,
    len: usize,
}

impl LayoutEntryBlocks {
    /// Admits blocks the builder produced under the invariant above.
    pub(super) const fn from_built(
        index: Box<[BlockSlot]>,
        tail: Box<[LayoutEntry]>,
        len: usize,
    ) -> Self {
        Self { index, tail, len }
    }

    /// Borrows the blocks for reading.
    pub(super) fn read(&self) -> EntryBlocks<'_> {
        EntryBlocks {
            index: &self.index,
            tail: &self.tail,
            first_full: self.index.first().and_then(|slot| slot.full.as_deref()),
            len: self.len,
        }
    }
}

/// A borrowed reading of [`LayoutEntryBlocks`]: no I/O, no allocation.
#[derive(Clone, Copy, Debug)]
pub(super) struct EntryBlocks<'a> {
    index: &'a [BlockSlot],
    tail: &'a [LayoutEntry],
    /// The first block when it is full, searched with a constant length.
    first_full: Option<&'a [LayoutEntry; BLOCK_ENTRIES]>,
    len: usize,
}

impl EntryBlocks<'_> {
    /// Returns the number of entries.
    pub(super) const fn len(self) -> usize {
        self.len
    }

    /// Returns the entry at canonical position `index`, if any.
    #[inline]
    pub(super) fn get(self, index: usize) -> Option<LayoutEntry> {
        let slot = self.index.get(index >> BLOCK_SHIFT)?;
        let within = index & (BLOCK_ENTRIES - 1);
        slot.full.as_deref().map_or_else(
            || self.tail.get(within).copied(),
            |block| block.get(within).copied(),
        )
    }

    /// Returns the number of leading entries whose offset satisfies
    /// `predicate`.
    ///
    /// A binary search over the slots' first offsets selects the block, then
    /// a binary search inside it, so `predicate` runs `O(log n)` times. When
    /// `predicate` partitions the offsets this is the slice `partition_point`
    /// of the whole sequence; otherwise it is unspecified but never exceeds
    /// [`len`](Self::len).
    #[inline]
    pub(super) fn partition_point_by_offset<P>(self, mut predicate: P) -> usize
    where
        P: FnMut(ChunkOffset) -> bool,
    {
        if self.index.len() <= 1 {
            return match self.first_full {
                Some(block) => search(block, predicate),
                None => search(self.tail, predicate),
            };
        }
        let leading = self
            .index
            .partition_point(|slot| predicate(slot.first_offset));
        leading
            .checked_sub(1)
            .map_or(0, |last| self.search_block(last, predicate))
    }

    /// Searches block `block` and returns the position of its partition
    /// point in the whole sequence.
    #[inline]
    fn search_block<P>(self, block: usize, predicate: P) -> usize
    where
        P: FnMut(ChunkOffset) -> bool,
    {
        let within = self
            .index
            .get(block)
            .map_or(0, |slot| match slot.full.as_deref() {
                // A full block's length is a constant, so its search compiles
                // to a fixed number of steps.
                Some(full) => search(full, predicate),
                None => search(self.tail, predicate),
            });
        // `block` full blocks precede block `block`, and `within` is at most
        // its length, so the sum is at most `len` and cannot saturate.
        block
            .saturating_mul(BLOCK_ENTRIES)
            .saturating_add(within)
            .min(self.len)
    }

    /// Returns the last entry whose offset satisfies `predicate`, with its
    /// position, or `None` when no entry does.
    ///
    /// This is the entry before the partition point, read from the block the
    /// search already selected, so it costs no second lookup. The selected
    /// block's first offset satisfies `predicate`, so the entry is always in
    /// that block. The same `O(log n)` bound and partition precondition as
    /// [`partition_point_by_offset`](Self::partition_point_by_offset) apply.
    #[inline]
    pub(super) fn last_by_offset<P>(self, mut predicate: P) -> Option<(usize, LayoutEntry)>
    where
        P: FnMut(ChunkOffset) -> bool,
    {
        if self.index.len() <= 1 {
            return match self.first_full {
                Some(full) => last_in(full, 0, predicate),
                None => last_in(self.tail, 0, predicate),
            };
        }
        let block = self
            .index
            .partition_point(|slot| predicate(slot.first_offset))
            .checked_sub(1)?;
        match self.index.get(block)?.full.as_deref() {
            Some(full) => last_in(full, block, predicate),
            None => last_in(self.tail, block, predicate),
        }
    }
}

/// The last entry of block `block` (holding `entries`) whose offset
/// satisfies `predicate`, with its position in the whole sequence.
#[inline]
fn last_in<P>(
    entries: &(impl AsRef<[LayoutEntry]> + ?Sized),
    block: usize,
    predicate: P,
) -> Option<(usize, LayoutEntry)>
where
    P: FnMut(ChunkOffset) -> bool,
{
    let within = search(entries, predicate).checked_sub(1)?;
    let entry = *entries.as_ref().get(within)?;
    let position = block.saturating_mul(BLOCK_ENTRIES).saturating_add(within);
    Some((position, entry))
}

#[inline]
fn search<P>(block: &(impl AsRef<[LayoutEntry]> + ?Sized), mut predicate: P) -> usize
where
    P: FnMut(ChunkOffset) -> bool,
{
    block
        .as_ref()
        .partition_point(|entry| predicate(entry.offset()))
}
