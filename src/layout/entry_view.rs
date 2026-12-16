//! Read-only ordered view of an admitted layout's entries.
//!
//! This module owns the storage-agnostic way to observe a layout's canonical
//! entries. ADR-0015 records why consumers must not depend on the entries
//! being one contiguous slice.

use core::iter::{Copied, FusedIterator};
use core::slice;

use super::LayoutEntry;
use crate::ChunkOffset;

/// A borrowed, read-only view of one admitted layout's canonical entries.
///
/// The view yields the same entries, in the same canonical order, as the
/// layout it borrows. It promises nothing about how they are stored: it does
/// not expose a slice, so storage may become segmented without changing any
/// consumer (see ADR-0015). Every operation performs no I/O and allocates
/// nothing.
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
    entries: &'layout [LayoutEntry],
}

impl<'layout> LayoutEntries<'layout> {
    pub(super) const fn new(entries: &'layout [LayoutEntry]) -> Self {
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
        self.entries.is_empty()
    }

    /// Returns the entry at canonical position `index`, or `None` when
    /// `index` is not less than [`len`](Self::len).
    #[must_use]
    pub fn get(&self, index: usize) -> Option<LayoutEntry> {
        self.entries.get(index).copied()
    }

    /// Returns an iterator over the entries in canonical order.
    ///
    /// The iterator reports its exact remaining length and can be consumed
    /// from either end.
    pub fn iter(&self) -> LayoutEntriesIter<'layout> {
        LayoutEntriesIter {
            inner: self.entries.iter().copied(),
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
    pub fn partition_point_by_offset<P>(&self, mut predicate: P) -> usize
    where
        P: FnMut(ChunkOffset) -> bool,
    {
        self.entries
            .partition_point(|entry| predicate(entry.offset()))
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
#[derive(Clone, Debug)]
pub struct LayoutEntriesIter<'layout> {
    inner: Copied<slice::Iter<'layout, LayoutEntry>>,
}

impl Iterator for LayoutEntriesIter<'_> {
    type Item = LayoutEntry;

    fn next(&mut self) -> Option<LayoutEntry> {
        self.inner.next()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }

    fn nth(&mut self, n: usize) -> Option<LayoutEntry> {
        self.inner.nth(n)
    }
}

impl DoubleEndedIterator for LayoutEntriesIter<'_> {
    fn next_back(&mut self) -> Option<LayoutEntry> {
        self.inner.next_back()
    }

    fn nth_back(&mut self, n: usize) -> Option<LayoutEntry> {
        self.inner.nth_back(n)
    }
}

impl ExactSizeIterator for LayoutEntriesIter<'_> {}

impl FusedIterator for LayoutEntriesIter<'_> {}
