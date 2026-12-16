//! Admitted semantic flat layout.

use super::layout_entry_blocks::LayoutEntryBlocks;
use super::{
    LayoutEntries, LayoutEntry, LayoutEntryLimit, LayoutValidationError,
    layout_admission::LayoutAdmission,
};
use crate::{BlobId, ChunkSpan, RegisteredStorageProfile};

/// A structurally valid flat layout under one registered storage profile.
///
/// Construction materializes one [`LayoutEntry`] per supplied span. It
/// performs no I/O and does not retain source bytes. Admission proves
/// structure and resource policy, not possession or content verification.
///
/// Entries are retained in blocks of 1,024 behind a block index, exactly
/// `48 × N + 16 × ⌈N / 1,024⌉` bytes for `N` entries, and are observed only
/// through [`entry_view`](Self::entry_view) (ADR-0015).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdmittedLayout {
    target: BlobId,
    profile: RegisteredStorageProfile,
    entries: LayoutEntryBlocks,
}

impl AdmittedLayout {
    /// Admits exact detector spans for one target blob and registered profile.
    ///
    /// This consumes `spans` and admits them one at a time into retained
    /// entry blocks, with memory proportional to the admitted entry count
    /// and bounded by `entry_limit`. Building the blocks holds at most
    /// 98,304 bytes of transient memory beyond the retained layout, whatever
    /// the count.
    ///
    /// # Errors
    ///
    /// Returns [`LayoutValidationError`] for resource-cap, allocation,
    /// cardinality, profile-bound, ordering, overflow, or aggregate failures.
    pub fn from_spans(
        target: BlobId,
        profile: RegisteredStorageProfile,
        spans: Vec<ChunkSpan>,
        entry_limit: LayoutEntryLimit,
    ) -> Result<Self, LayoutValidationError> {
        Self::from_entries(
            target,
            profile,
            spans.into_iter().map(LayoutEntry::from),
            entry_limit,
        )
    }

    /// Admits a complete, counted entry sequence.
    ///
    /// The count is checked against `entry_limit` before anything else, so an
    /// oversized sequence reports its whole length, then the entries are
    /// admitted one at a time.
    pub(super) fn from_entries(
        target: BlobId,
        profile: RegisteredStorageProfile,
        entries: impl ExactSizeIterator<Item = LayoutEntry>,
        entry_limit: LayoutEntryLimit,
    ) -> Result<Self, LayoutValidationError> {
        check_entry_limit(entries.len(), entry_limit)?;
        let mut admission = LayoutAdmission::new(profile, entry_limit);
        for entry in entries {
            admission.push(entry)?;
        }
        admission.finish(target)
    }

    pub(super) const fn from_validated_blocks(
        target: BlobId,
        profile: RegisteredStorageProfile,
        entries: LayoutEntryBlocks,
    ) -> Self {
        Self {
            target,
            profile,
            entries,
        }
    }

    /// Returns the exact target logical blob identity.
    #[must_use]
    pub const fn target(&self) -> BlobId {
        self.target
    }

    /// Returns the registered deterministic storage profile.
    #[must_use]
    pub const fn profile(&self) -> RegisteredStorageProfile {
        self.profile
    }

    /// Returns a read-only view of the canonical ordered semantic entries.
    ///
    /// The view yields exactly the entries of this layout, in canonical order,
    /// and does not promise that they are stored contiguously (ADR-0015). It
    /// performs no I/O and does not allocate. It replaces the contiguous
    /// `entries() -> &[LayoutEntry]` accessor, which a one-pass stream cannot
    /// honour without a second live copy of the entries.
    #[must_use]
    #[inline]
    pub fn entry_view(&self) -> LayoutEntries<'_> {
        LayoutEntries::new(self.entries.read())
    }
}

pub(super) fn check_entry_limit(
    observed: usize,
    limit: LayoutEntryLimit,
) -> Result<(), LayoutValidationError> {
    let maximum = usize::try_from(limit.get()).map_err(|_source| {
        LayoutValidationError::EntryLimitHostWidth {
            observed: limit.get(),
        }
    })?;
    if observed > maximum {
        return Err(LayoutValidationError::EntryLimitExceeded {
            maximum: limit.get(),
            observed,
        });
    }
    Ok(())
}
