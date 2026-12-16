//! Read-only ordered view of an admitted layout's entries.
//!
//! This module owns the storage-agnostic way to observe a layout's canonical
//! entries. ADR-0015 records why consumers must not depend on the entries
//! being one contiguous slice.

use core::iter::FusedIterator;

use super::LayoutEntry;
use super::layout_entry_blocks::EntryBlocks;
use crate::ChunkOffset;

/// A borrowed, read-only view of one admitted layout's canonical entries.
///
/// The view yields the same entries, in the same canonical order, as the
/// layout it borrows. It promises nothing about how they are stored: it does
/// not expose a slice, so the entries can live in fixed-size blocks (see
/// ADR-0015) and storage can change again without changing any consumer.
/// Indexed access and offset partitioning stay `O(1)` and `O(log n)`. Every
/// operation performs no I/O and allocates nothing.
///
/// # Examples
///
/// ```
/// use keep::{AdmittedLayout, BlobId, FastCdc, LayoutEntryLimit, RegisteredStorageProfile};
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let source = vec![7_u8; 300_000];
/// let mut spans = Vec::new();
/// let mut detector = FastCdc::new();
/// detector.feed(&source, |span| spans.push(span))?;
/// spans.extend(detector.finish()?);
/// let layout = AdmittedLayout::from_spans(
///     BlobId::hash_bytes(&source)?,
///     RegisteredStorageProfile::FAST_CDC_64K_V1,
///     spans,
///     LayoutEntryLimit::MAXIMUM,
/// )?;
///
/// let entries = layout.entry_view();
/// assert_eq!(entries.len(), 2);
/// assert_eq!(entries.get(0).map(|entry| entry.offset().get()), Some(0));
/// assert_eq!(entries.get(2), None);
/// // The entry holding byte 262_144 is the last one whose offset is at or
/// // before that byte.
/// let holding = entries.partition_point_by_offset(|offset| offset.get() <= 262_144);
/// assert_eq!(holding, 2);
/// # Ok(())
/// # }
/// ```
#[derive(Clone, Copy, Debug)]
pub struct LayoutEntries<'layout> {
    entries: EntryBlocks<'layout>,
}

impl<'layout> LayoutEntries<'layout> {
    pub(super) const fn new(entries: EntryBlocks<'layout>) -> Self {
        Self { entries }
    }

    /// Returns the number of entries.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns whether the layout has no entries, which holds exactly for the
    /// empty blob.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.entries.len() == 0
    }

    /// Returns the entry at canonical position `index`, or `None` when
    /// `index` is not less than [`len`](Self::len).
    #[must_use]
    #[inline]
    pub fn get(&self, index: usize) -> Option<LayoutEntry> {
        self.entries.get(index)
    }

    /// Returns an iterator over the entries in canonical order.
    ///
    /// The iterator reports its exact remaining length and can be consumed
    /// from either end.
    pub const fn iter(&self) -> LayoutEntriesIter<'layout> {
        LayoutEntriesIter {
            entries: self.entries,
            front: 0,
            back: self.entries.len(),
        }
    }

    /// Returns the number of leading entries whose offset satisfies
    /// `predicate`.
    ///
    /// Entry offsets strictly increase, so any predicate that holds for every
    /// offset below some threshold and for none at or above it partitions the
    /// entries, and the result is the index of the first entry for which it
    /// fails (or [`len`](Self::len) when it never fails). For a predicate that
    /// does not partition the offsets the result is unspecified but never
    /// exceeds [`len`](Self::len). This performs `O(log n)` calls to
    /// `predicate`.
    #[inline]
    pub fn partition_point_by_offset<P>(&self, predicate: P) -> usize
    where
        P: FnMut(ChunkOffset) -> bool,
    {
        self.entries.partition_point_by_offset(predicate)
    }

    /// Returns the last entry whose offset satisfies `predicate`, with its
    /// position: the entry before
    /// [`partition_point_by_offset`](Self::partition_point_by_offset), read
    /// without a second lookup. `None` when no entry satisfies it.
    #[inline]
    pub(super) fn last_by_offset<P>(&self, predicate: P) -> Option<(usize, LayoutEntry)>
    where
        P: FnMut(ChunkOffset) -> bool,
    {
        self.entries.last_by_offset(predicate)
    }
}

impl<'layout> IntoIterator for LayoutEntries<'layout> {
    type Item = LayoutEntry;
    type IntoIter = LayoutEntriesIter<'layout>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'layout> IntoIterator for &LayoutEntries<'layout> {
    type Item = LayoutEntry;
    type IntoIter = LayoutEntriesIter<'layout>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// An iterator over one admitted layout's entries in canonical order.
///
/// Created by [`LayoutEntries::iter`]. It knows its exact remaining length,
/// iterates from either end, and keeps returning `None` once exhausted.
/// Each step is one indexed read, so `nth` and `nth_back` skip in constant
/// time.
#[derive(Clone, Debug)]
pub struct LayoutEntriesIter<'layout> {
    entries: EntryBlocks<'layout>,
    /// Position of the next entry from the front.
    front: usize,
    /// One past the position of the next entry from the back.
    back: usize,
}

impl Iterator for LayoutEntriesIter<'_> {
    type Item = LayoutEntry;

    fn next(&mut self) -> Option<LayoutEntry> {
        if self.front >= self.back {
            return None;
        }
        let entry = self.entries.get(self.front)?;
        self.front = self.front.saturating_add(1);
        Some(entry)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = self.back.saturating_sub(self.front);
        (remaining, Some(remaining))
    }

    fn nth(&mut self, n: usize) -> Option<LayoutEntry> {
        self.front = self.front.saturating_add(n).min(self.back);
        self.next()
    }
}

impl DoubleEndedIterator for LayoutEntriesIter<'_> {
    fn next_back(&mut self) -> Option<LayoutEntry> {
        if self.front >= self.back {
            return None;
        }
        let position = self.back.checked_sub(1)?;
        let entry = self.entries.get(position)?;
        self.back = position;
        Some(entry)
    }

    fn nth_back(&mut self, n: usize) -> Option<LayoutEntry> {
        self.back = self.back.saturating_sub(n).max(self.front);
        self.next_back()
    }
}

impl ExactSizeIterator for LayoutEntriesIter<'_> {}

impl FusedIterator for LayoutEntriesIter<'_> {}
