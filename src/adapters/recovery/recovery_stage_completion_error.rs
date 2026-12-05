//! This module owns ordered complete-stage recovery failures.

use std::error::Error;
use std::fmt;
use std::io;

use super::{
    RecoveryStage, RecoveryStageCompletionPool, RecoveryStageCompletionStorageError,
    RecoveryStageCompletionTarget, RecoveryStageDiscardOutcome, RecoveryStageDiscardStorageError,
    RecoveryStagePoolOutcome,
};

/// Exact failed phase of complete-stage recovery execution.
///
/// No variant is a receipt. `SynchronizePool` carries the outcome that
/// `link_stage_or_admit_pool` returned in this invocation (`verify_pool` runs
/// between it and the failed sync and returns no outcome), and
/// `SynchronizeStaging` carries the outcome that `remove_stage_if_matching`
/// returned immediately before the failed sync. Both leave directory
/// durability unconfirmed. A variant whose own capability returned
/// the error makes no claim that the capability had, or did not have, effects;
/// a retry must observe the names again.
#[derive(Debug)]
pub enum RecoveryStageCompletionError {
    /// Verifying and synchronizing the exact present stage returned an error.
    SynchronizeStage {
        /// Fixed stage named by the request.
        stage: RecoveryStage,
        /// Exact underlying verification or synchronization failure.
        source: Box<RecoveryStageCompletionStorageError>,
    },
    /// Linking the exact stage or admitting an existing coordinate returned an error.
    LinkOrAdmit {
        /// Validated immutable-pool target.
        target: RecoveryStageCompletionTarget,
        /// Exact underlying storage failure.
        source: Box<RecoveryStageCompletionStorageError>,
    },
    /// The immutable-pool entry did not verify exactly.
    VerifyPool {
        /// Validated immutable-pool target.
        target: RecoveryStageCompletionTarget,
        /// Exact underlying verification failure.
        source: Box<RecoveryStageCompletionStorageError>,
    },
    /// Synchronizing the immutable-pool directory failed after link or admission.
    SynchronizePool {
        /// Selected immutable pool.
        pool: RecoveryStageCompletionPool,
        /// Link or prior presence returned by `link_stage_or_admit_pool`, before
        /// pool verification and the failed sync.
        /// This is not a durable receipt; directory durability is unconfirmed.
        outcome: RecoveryStagePoolOutcome,
        /// Exact underlying synchronization failure.
        source: io::Error,
    },
    /// Removing the exact stage or admitting its absence returned an error.
    RemoveStage {
        /// Exact underlying removal error.
        source: RecoveryStageDiscardStorageError,
    },
    /// Synchronizing the staging directory failed after removal or absent retry.
    SynchronizeStaging {
        /// Fixed stage named by the request.
        stage: RecoveryStage,
        /// Removal or prior absence established before the failed sync.
        /// This is not a durable receipt; directory durability is unconfirmed.
        outcome: RecoveryStageDiscardOutcome,
        /// Exact underlying synchronization failure.
        source: io::Error,
    },
}

impl fmt::Display for RecoveryStageCompletionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SynchronizeStage { stage, source } => {
                write!(
                    formatter,
                    "failed to synchronize complete {stage}: {source}"
                )
            }
            Self::LinkOrAdmit { target, source } => write!(
                formatter,
                "{} recovery target link or admission stopped (effects unconfirmed): {source}",
                target.pool()
            ),
            Self::VerifyPool { target, source } => write!(
                formatter,
                "failed to verify the {} recovery target: {source}",
                target.pool()
            ),
            Self::SynchronizePool {
                pool,
                outcome,
                source,
            } => write!(
                formatter,
                "failed to synchronize the {pool} pool after {outcome:?} (durability unconfirmed): {source}"
            ),
            Self::RemoveStage { source } => write!(
                formatter,
                "completed stage removal stopped (effects unconfirmed): {source}"
            ),
            Self::SynchronizeStaging {
                stage,
                outcome,
                source,
            } => write!(
                formatter,
                "failed to synchronize staging after {stage} {outcome:?} (durability unconfirmed): {source}"
            ),
        }
    }
}

impl Error for RecoveryStageCompletionError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::SynchronizeStage { source, .. }
            | Self::LinkOrAdmit { source, .. }
            | Self::VerifyPool { source, .. } => Some(source.as_ref()),
            Self::SynchronizePool { source, .. } | Self::SynchronizeStaging { source, .. } => {
                Some(source)
            }
            Self::RemoveStage { source } => Some(source),
        }
    }
}
