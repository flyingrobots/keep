//! Comparable projections of public segment-stage classification results.

use std::error::Error;

use keep::{
    RecoverySegmentStage, RecoverySegmentStageError, RecoverySegmentTruncation, SegmentReadError,
    SegmentRecordIdentity,
};

/// Every field of a duplicate-identity refusal.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DuplicateCoordinates {
    /// Repeated logical identity.
    pub identity: SegmentRecordIdentity,
    /// First zero-based record position.
    pub first_index: u32,
    /// Repeated zero-based record position.
    pub duplicate_index: u32,
    /// First physical record offset.
    pub first_offset: u64,
    /// Repeated physical record offset.
    pub duplicate_offset: u64,
}

/// One classification result reduced to the facts these laws compare.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StageOutcome {
    /// A reusable prefix.
    Reusable {
        /// Complete admitted records.
        record_count: u32,
        /// Validated prefix byte length.
        length: u64,
    },
    /// An exact truncation.
    Truncated(RecoverySegmentTruncation),
    /// A duplicate-identity refusal.
    Duplicate(DuplicateCoordinates),
    /// Any other result, as its debug text.
    Unexpected(String),
}

/// Finds the duplicate-identity refusal anywhere in an error's source chain.
pub fn duplicate_cause(error: &(dyn Error + 'static)) -> Option<DuplicateCoordinates> {
    let mut current = Some(error);
    while let Some(cause) = current {
        if let Some(&SegmentReadError::DuplicateRecordIdentity {
            identity,
            first_index,
            duplicate_index,
            first_offset,
            duplicate_offset,
        }) = cause.downcast_ref::<SegmentReadError>()
        {
            return Some(DuplicateCoordinates {
                identity,
                first_index,
                duplicate_index,
                first_offset,
                duplicate_offset,
            });
        }
        current = cause.source();
    }
    None
}

/// Reduces one classifier result to its comparable facts.
pub fn stage_outcome(
    result: Result<RecoverySegmentStage<'_>, RecoverySegmentStageError>,
) -> StageOutcome {
    match result {
        Ok(RecoverySegmentStage::Reusable(reusable)) => StageOutcome::Reusable {
            record_count: reusable.record_count(),
            length: reusable.length().get(),
        },
        Ok(RecoverySegmentStage::Truncated(truncation)) => StageOutcome::Truncated(truncation),
        Ok(RecoverySegmentStage::Complete(_)) => StageOutcome::Unexpected("complete".to_owned()),
        Err(error) => refusal_outcome(&error),
    }
}

/// Reduces a classification or assessment refusal to its comparable facts.
pub fn refusal_outcome(error: &(dyn Error + 'static)) -> StageOutcome {
    duplicate_cause(error).map_or_else(
        || StageOutcome::Unexpected(format!("{error:?}")),
        StageOutcome::Duplicate,
    )
}
