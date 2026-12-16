//! Minimal ordered overlap planning for one admitted layout.

use crate::{BlobLength, ByteRange, ChunkLength, ChunkOffset};

use super::{AdmittedLayout, RangePlanError};

/// The minimal ordered layout-entry interval overlapping one requested range.
///
/// Empty ranges select no entries. This plan identifies logical entries only;
/// it contains no physical location, loaded bytes, or verification claim.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[must_use = "a range plan records the exact layout entries that may be loaded"]
pub struct RangePlan {
    requested: ByteRange,
    first_entry: Option<usize>,
    entry_count: usize,
    end_entry: usize,
}

impl RangePlan {
    /// Returns the requested logical byte range.
    #[must_use]
    pub const fn requested(self) -> ByteRange {
        self.requested
    }

    /// Returns the first overlapping layout-entry index, if any.
    #[must_use]
    pub const fn first_entry(self) -> Option<usize> {
        self.first_entry
    }

    /// Returns the number of overlapping layout entries.
    #[must_use]
    pub const fn entry_count(self) -> usize {
        self.entry_count
    }

    pub(crate) const fn end_entry(self) -> usize {
        self.end_entry
    }
}

impl AdmittedLayout {
    /// Plans the minimal ordered entries overlapping `requested`.
    ///
    /// Zero-length ranges at any coordinate through end-of-blob are lawful and
    /// select no entries. This operation performs no I/O, does not allocate,
    /// and inspects `O(log n)` entries for a layout of `n` entries.
    ///
    /// # Errors
    ///
    /// Returns [`RangePlanError`] when the requested range exceeds the target
    /// blob or checked layout-entry arithmetic cannot produce a plan.
    pub fn plan_range(&self, requested: ByteRange) -> Result<RangePlan, RangePlanError> {
        ensure_in_bounds(requested, self.target().logical_length())?;
        if requested.is_empty() {
            return Ok(RangePlan {
                requested,
                first_entry: None,
                entry_count: 0,
                end_entry: 0,
            });
        }
        plan_nonempty(self, requested)
    }
}

const fn ensure_in_bounds(
    requested: ByteRange,
    target_length: BlobLength,
) -> Result<(), RangePlanError> {
    if requested.offset().get() > target_length.get() || requested.end().get() > target_length.get()
    {
        return Err(RangePlanError::OutOfBounds {
            requested,
            target_length,
        });
    }
    Ok(())
}

/// Selects the overlapping interval by binary search over entry offsets.
///
/// Admission proves the offsets start at zero, strictly increase, and tile
/// the target without gaps. So the first overlapping entry is the last one
/// starting at or before `requested.offset()`, and the interval ends before
/// the first entry starting at or after `requested.end()`. The checks that
/// remain refuse instead of trusting that proof if it were ever violated.
fn plan_nonempty(
    layout: &AdmittedLayout,
    requested: ByteRange,
) -> Result<RangePlan, RangePlanError> {
    let entries = layout.entry_view();
    let start = requested.offset().get();
    let no_overlap = || RangePlanError::NoOverlap {
        requested,
        target_length: layout.target().logical_length(),
    };
    let first = entries
        .partition_point_by_offset(|offset| offset.get() <= start)
        .checked_sub(1)
        .ok_or_else(no_overlap)?;
    let entry = entries.get(first).ok_or_else(no_overlap)?;
    if checked_entry_end(first, entry.offset(), entry.chunk_id().length())? <= start {
        return Err(no_overlap());
    }
    let end_entry =
        entries.partition_point_by_offset(|offset| offset.get() < requested.end().get());
    let entry_count =
        end_entry
            .checked_sub(first)
            .ok_or(RangePlanError::EntryIntervalInverted {
                first,
                end: end_entry,
            })?;
    if entry_count == 0 {
        return Err(no_overlap());
    }
    Ok(RangePlan {
        requested,
        first_entry: Some(first),
        entry_count,
        end_entry,
    })
}

fn checked_entry_end(
    index: usize,
    offset: ChunkOffset,
    length: ChunkLength,
) -> Result<u64, RangePlanError> {
    offset
        .get()
        .checked_add(u64::from(length.get()))
        .ok_or(RangePlanError::EntryEndOverflow {
            index,
            offset,
            length,
        })
}
