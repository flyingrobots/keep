//! Admission of flat-layout entries one at a time, in canonical order.
//!
//! This module owns incremental admission: a producer that learns entries
//! one by one (a CDC stream) admits them straight into the list that becomes
//! the retained layout, so no second per-entry buffer is held alongside it.
//!
//! Refusals are identical, in value and in order, to checking the complete
//! list at once. Batch validation checks each entry's offset, then its
//! profile length, whose minimum depends on whether the entry is final, then
//! its checked end. Whether an entry is final is unknown until the next push
//! or [`LayoutAdmission::finish`], so the newest entry's length and end checks
//! are deferred until then. The first refusal is recorded, not returned, so
//! that the target's cardinality refusal can still take precedence at
//! `finish`, as it does in batch validation. Only the entry limit, which takes
//! precedence over every other refusal, and allocation failure are returned
//! by [`LayoutAdmission::push`] itself.

use super::admitted::check_entry_limit;
use super::validation::{
    EntryFinality, checked_end, entry_index, validate_aggregate, validate_cardinality,
    validate_offset, validate_profile_length,
};
use super::{AdmittedLayout, LayoutEntry, LayoutEntryLimit, LayoutValidationError};
use crate::{BlobId, RegisteredStorageProfile};

/// An in-progress layout whose entries arrive one at a time.
///
/// Memory is one [`LayoutEntry`] per admitted entry plus the list's growth
/// slack, bounded by the entry limit. Nothing is retained after a recorded
/// refusal.
#[must_use = "a layout admission produces nothing until it is finished"]
#[derive(Debug)]
#[allow(
    clippy::redundant_pub_crate,
    reason = "the reference adapter admits entries through this domain law while streaming"
)]
pub(crate) struct LayoutAdmission {
    profile: RegisteredStorageProfile,
    entry_limit: LayoutEntryLimit,
    entries: Vec<LayoutEntry>,
    observed: usize,
    expected_offset: u64,
    pending: Option<PendingEntry>,
    refusal: Option<LayoutValidationError>,
}

/// The newest entry: its offset is checked, its length and end are not yet.
#[derive(Clone, Copy, Debug)]
struct PendingEntry {
    index: u32,
    entry: LayoutEntry,
}

impl LayoutAdmission {
    /// Starts an empty admission under `profile` and `entry_limit`.
    ///
    /// This does not allocate.
    pub(crate) const fn new(
        profile: RegisteredStorageProfile,
        entry_limit: LayoutEntryLimit,
    ) -> Self {
        Self {
            profile,
            entry_limit,
            entries: Vec::new(),
            observed: 0,
            expected_offset: 0,
            pending: None,
            refusal: None,
        }
    }

    /// Starts an admission that reserves room for exactly `capacity` entries.
    ///
    /// # Errors
    ///
    /// Returns [`LayoutValidationError::Allocation`] when the reservation fails.
    pub(super) fn with_capacity(
        profile: RegisteredStorageProfile,
        entry_limit: LayoutEntryLimit,
        capacity: usize,
    ) -> Result<Self, LayoutValidationError> {
        let mut admission = Self::new(profile, entry_limit);
        admission
            .entries
            .try_reserve_exact(capacity)
            .map_err(|source| LayoutValidationError::Allocation { source })?;
        Ok(admission)
    }

    /// Admits the next entry in canonical order.
    ///
    /// An ordering, profile-length or overflow refusal is recorded and
    /// reported by [`finish`](Self::finish); later pushes still count toward
    /// the entry limit but store nothing.
    ///
    /// # Errors
    ///
    /// Returns [`LayoutValidationError::EntryLimitExceeded`] (or a host-width
    /// or count-overflow refusal) for the first entry beyond the limit, and
    /// [`LayoutValidationError::Allocation`] when the entry cannot be stored.
    pub(crate) fn push(&mut self, entry: LayoutEntry) -> Result<(), LayoutValidationError> {
        let position = self.observed;
        let observed =
            position
                .checked_add(1)
                .ok_or(LayoutValidationError::EntryIndexOutOfRange {
                    observed: usize::MAX,
                })?;
        check_entry_limit(observed, self.entry_limit)?;
        if self.refusal.is_some() {
            self.observed = observed;
            return Ok(());
        }
        self.entries
            .try_reserve(1)
            .map_err(|source| LayoutValidationError::Allocation { source })?;
        self.observed = observed;
        match self.admit_offset(position, entry) {
            Ok(pending) => {
                self.pending = Some(pending);
                self.entries.push(entry);
            }
            Err(refusal) => self.record(refusal),
        }
        Ok(())
    }

    /// Settles the previous entry as non-final, then checks `entry`'s offset.
    fn admit_offset(
        &mut self,
        position: usize,
        entry: LayoutEntry,
    ) -> Result<PendingEntry, LayoutValidationError> {
        if let Some(previous) = self.pending.take() {
            self.expected_offset = self.settle(previous, EntryFinality::NonFinal)?;
        }
        let index = entry_index(position)?;
        validate_offset(index, self.expected_offset, entry.offset().get())?;
        Ok(PendingEntry { index, entry })
    }

    /// Checks a pending entry's profile length and returns its checked end.
    fn settle(
        &self,
        pending: PendingEntry,
        finality: EntryFinality,
    ) -> Result<u64, LayoutValidationError> {
        let length = pending.entry.chunk_id().length().get();
        validate_profile_length(finality, pending.index, length, self.profile)?;
        checked_end(pending.index, pending.entry.offset().get(), length)
    }

    fn record(&mut self, refusal: LayoutValidationError) {
        self.refusal = Some(refusal);
        self.pending = None;
        self.entries = Vec::new();
    }

    /// Completes admission for the exact `target` blob.
    ///
    /// Refusal precedence matches batch validation: entry limit, then target
    /// cardinality, then the first recorded entry refusal, then the final
    /// entry's length and end, then the aggregate length. On success the
    /// entry list is compacted to its exact length; when it carries growth
    /// slack this copies it once, so the old and new lists are briefly live
    /// together.
    ///
    /// # Errors
    ///
    /// Returns the first [`LayoutValidationError`] in that order, or
    /// [`LayoutValidationError::Allocation`] when compaction fails.
    pub(crate) fn finish(self, target: BlobId) -> Result<AdmittedLayout, LayoutValidationError> {
        check_entry_limit(self.observed, self.entry_limit)?;
        validate_cardinality(target, self.observed)?;
        if let Some(refusal) = self.refusal {
            return Err(refusal);
        }
        let end = match self.pending {
            Some(last) => self.settle(last, EntryFinality::Final)?,
            None => self.expected_offset,
        };
        validate_aggregate(target, end)?;
        let entries = compact(self.entries)?;
        Ok(AdmittedLayout::from_validated_entries(
            target,
            self.profile,
            entries,
        ))
    }
}

/// Returns `entries` with capacity equal to length, copying when needed.
fn compact(entries: Vec<LayoutEntry>) -> Result<Vec<LayoutEntry>, LayoutValidationError> {
    if entries.capacity() == entries.len() {
        return Ok(entries);
    }
    let mut exact = Vec::new();
    exact
        .try_reserve_exact(entries.len())
        .map_err(|source| LayoutValidationError::Allocation { source })?;
    exact.extend_from_slice(&entries);
    Ok(exact)
}

#[cfg(test)]
#[path = "layout_admission_tests.rs"]
mod tests;
