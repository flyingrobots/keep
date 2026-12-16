//! Admitted semantic flat layout.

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
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdmittedLayout {
    target: BlobId,
    profile: RegisteredStorageProfile,
    entries: Box<[LayoutEntry]>,
}

impl AdmittedLayout {
    /// Admits exact detector spans for one target blob and registered profile.
    ///
    /// This consumes and materializes `spans`, with memory proportional to the
    /// admitted entry count and bounded by `entry_limit`.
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
    /// oversized sequence reports its whole length, then exactly that many
    /// entries are reserved and admitted one at a time.
    pub(super) fn from_entries(
        target: BlobId,
        profile: RegisteredStorageProfile,
        entries: impl ExactSizeIterator<Item = LayoutEntry>,
        entry_limit: LayoutEntryLimit,
    ) -> Result<Self, LayoutValidationError> {
        check_entry_limit(entries.len(), entry_limit)?;
        let mut admission = LayoutAdmission::with_capacity(profile, entry_limit, entries.len())?;
        for entry in entries {
            admission.push(entry)?;
        }
        admission.finish(target)
    }

    pub(super) fn from_validated_entries(
        target: BlobId,
        profile: RegisteredStorageProfile,
        entries: Vec<LayoutEntry>,
    ) -> Self {
        Self {
            target,
            profile,
            entries: entries.into_boxed_slice(),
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

    /// Returns the canonical ordered semantic entries as one contiguous slice.
    ///
    /// Deprecated by ADR-0015: a contiguous entry array cannot be built from a
    /// one-pass stream without a second live copy of the entries, so this
    /// accessor is removed when entry storage becomes segmented. Use
    /// [`entry_view`](Self::entry_view), which yields the same entries in the
    /// same order without promising contiguity.
    #[deprecated(
        note = "use `AdmittedLayout::entry_view`; ADR-0015 removes the contiguous accessor"
    )]
    #[must_use]
    pub const fn entries(&self) -> &[LayoutEntry] {
        &self.entries
    }

    /// Returns a read-only view of the canonical ordered semantic entries.
    ///
    /// The view yields exactly the entries of this layout, in canonical order,
    /// and does not promise that they are stored contiguously (ADR-0015). It
    /// performs no I/O and does not allocate.
    #[must_use]
    pub const fn entry_view(&self) -> LayoutEntries<'_> {
        LayoutEntries::new(&self.entries)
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
