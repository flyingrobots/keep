//! Ordered admission of untrusted decoded entry coordinates.

use super::admitted::check_entry_limit;
use super::layout_entry_block_builder::LayoutEntryBlockBuilder;
use super::validation::{
    EntryFinality, checked_end, entry_index, validate_aggregate, validate_cardinality,
    validate_offset, validate_positive_length, validate_profile_length,
};
use super::{AdmittedLayout, LayoutEntry, LayoutEntryLimit, LayoutValidationError};
use crate::{BlobId, ChunkId, ChunkLength, ChunkOffset, RegisteredStorageProfile};

/// One decoded entry's offset, length and digest, not yet validated.
type Coordinates = (u64, u32, [u8; 32]);

impl AdmittedLayout {
    pub(crate) fn from_decoded_coordinates(
        target: BlobId,
        profile: RegisteredStorageProfile,
        entry_count: usize,
        coordinates: impl IntoIterator<Item = Coordinates>,
        entry_limit: LayoutEntryLimit,
    ) -> Result<Self, LayoutValidationError> {
        check_entry_limit(entry_count, entry_limit)?;
        validate_cardinality(target, entry_count)?;
        // The declared count is checked above but not trusted for sizing:
        // entries are admitted into blocks as they arrive, exactly as a
        // one-pass stream admits them, so one growth schedule and one
        // transient bound cover every construction path.
        let mut entries = LayoutEntryBlockBuilder::new();
        let mut position = 0_usize;
        let mut expected_offset = 0_u64;
        for decoded in coordinates {
            let (entry, end) =
                admit_decoded(position, entry_count, expected_offset, decoded, profile)?;
            entries.push(entry).map_err(allocation)?;
            expected_offset = end;
            position = position
                .checked_add(1)
                .ok_or(LayoutValidationError::EntryIndexOutOfRange { observed: position })?;
        }
        if position != entry_count {
            return Err(LayoutValidationError::EntryCountMismatch {
                expected: entry_count,
                observed: position,
            });
        }
        validate_aggregate(target, expected_offset)?;
        let entries = entries.finish().map_err(allocation)?;
        Ok(Self::from_validated_blocks(target, profile, entries))
    }
}

/// Validates the entry at `position` of `entry_count` and returns it with
/// its checked end.
fn admit_decoded(
    position: usize,
    entry_count: usize,
    expected_offset: u64,
    (offset, length, digest): Coordinates,
    profile: RegisteredStorageProfile,
) -> Result<(LayoutEntry, u64), LayoutValidationError> {
    if position >= entry_count {
        let observed = position
            .checked_add(1)
            .ok_or(LayoutValidationError::EntryIndexOutOfRange { observed: position })?;
        return Err(LayoutValidationError::EntryCountMismatch {
            expected: entry_count,
            observed,
        });
    }
    let index = entry_index(position)?;
    validate_offset(index, expected_offset, offset)?;
    validate_positive_length(index, length)?;
    let finality = EntryFinality::at(position, entry_count);
    validate_profile_length(finality, index, length, profile)?;
    let end = checked_end(index, offset, length)?;
    let id = ChunkId::from_validated_parts(ChunkLength::from_validated(length), digest);
    let entry = LayoutEntry::from_validated_parts(ChunkOffset::from_validated(offset), id);
    Ok((entry, end))
}

const fn allocation(source: std::collections::TryReserveError) -> LayoutValidationError {
    LayoutValidationError::Allocation { source }
}
