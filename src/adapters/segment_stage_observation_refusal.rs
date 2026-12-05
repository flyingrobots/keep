//! This module owns refusals of the stage-observation write contract.
//!
//! Each refusal travels as the payload of the `io::Error` that
//! `ObservedSegmentStage` returns from `Write::write`, so callers recover it
//! with `io::Error::get_ref` and `downcast_ref` instead of parsing a message.

use std::error::Error;
use std::fmt;

/// Why an observed stage write refused, distinct from stage and observer I/O.
///
/// Evidence fields carry byte counts, never content bytes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum SegmentStageObservationRefusal {
    /// The observer allowed more bytes than the write offered.
    ///
    /// Refused before the stage receives any byte of this write.
    WriteLimitExceedsInput {
        /// Bytes the caller offered to this write.
        requested: usize,
        /// Bytes the observer allowed.
        allowed: usize,
    },
    /// The stage reported writing more bytes than it was offered.
    ///
    /// The stage has already acted; its report cannot be trusted as a count.
    WriteExceedsLimit {
        /// Bytes offered to the stage.
        allowed: usize,
        /// Bytes the stage reported written.
        written: usize,
    },
}

impl fmt::Display for SegmentStageObservationRefusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::WriteLimitExceedsInput { .. } => "observer write limit exceeds input",
            Self::WriteExceedsLimit { .. } => "stage exceeded observed write limit",
        })
    }
}

impl Error for SegmentStageObservationRefusal {}
