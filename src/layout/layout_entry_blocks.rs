//! Retained storage of an admitted layout's entries in fixed-size blocks.
//!
//! This module owns how a completed layout holds its entries: blocks of
//! [`BLOCK_ENTRIES`] entries, every block full except the last, reached
//! through an index of one 16-byte boxed-slice pointer per block. A full
//! block is never copied, so a layout of any length is built without a
//! second live copy of its entries (ADR-0015; the build and its transient
//! bound are owned by `layout_entry_block_builder`).
//!
//! Retained bytes are exactly `48 × N + 16 × ⌈N / 1,024⌉` for `N` entries:
//! the index and the last block hold no growth slack.

use super::LayoutEntry;

/// Entries per block: 1,024 entries of 48 bytes is 48 KiB.
pub(super) const BLOCK_ENTRIES: usize = 1_024;

/// A completed layout's entries in canonical order, stored in blocks.
///
/// Invariant: every block holds exactly [`BLOCK_ENTRIES`] entries except the
/// last, which holds between one and [`BLOCK_ENTRIES`]; there is no empty
/// block; `len` is the total. Only the builder constructs this, so equality
/// of the blocks is equality of the entry sequences.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct LayoutEntryBlocks {
    blocks: Box<[Box<[LayoutEntry]>]>,
    len: usize,
}

impl LayoutEntryBlocks {
    /// Admits blocks the builder produced under the invariant above.
    pub(super) const fn from_built(blocks: Box<[Box<[LayoutEntry]>]>, len: usize) -> Self {
        Self { blocks, len }
    }

    /// Returns the number of entries.
    pub(super) const fn len(&self) -> usize {
        self.len
    }

    /// Returns the entry at canonical position `index`, if any.
    pub(super) fn get(&self, index: usize) -> Option<LayoutEntry> {
        let block = self.blocks.get(index.checked_div(BLOCK_ENTRIES)?)?;
        block.get(index.checked_rem(BLOCK_ENTRIES)?).copied()
    }

    /// Returns the number of leading entries satisfying `predicate`.
    ///
    /// A binary search over each block's first entry selects the block,
    /// then a binary search inside it, so `predicate` runs `O(log n)` times.
    /// When `predicate` partitions the entries this is the slice
    /// `partition_point` of the whole sequence; otherwise it is unspecified
    /// but never exceeds [`len`](Self::len).
    pub(super) fn partition_point<P>(&self, mut predicate: P) -> usize
    where
        P: FnMut(&LayoutEntry) -> bool,
    {
        let leading = self
            .blocks
            .partition_point(|block| block.first().is_some_and(&mut predicate));
        let Some(last) = leading.checked_sub(1) else {
            return 0;
        };
        let within = self
            .blocks
            .get(last)
            .map_or(0, |block| block.partition_point(&mut predicate));
        // `last` full blocks precede block `last`, and `within` is at most its
        // length, so the sum is at most `len` and cannot saturate.
        last.saturating_mul(BLOCK_ENTRIES)
            .saturating_add(within)
            .min(self.len)
    }
}
