//! This module owns ordered next-head finalization failures.

use std::error::Error;
use std::fmt;
use std::io;

use super::{
    RecoveryNextHeadFinalizationOutcome, RecoveryNextHeadFinalizationStorageError,
    RecoveryNextHeadFinalizationTarget, RecoveryStageEvidence,
};

/// Exact failed phase of recovery next-head finalization.
#[derive(Debug)]
pub enum RecoveryNextHeadFinalizationError {
    /// Observed current state or the candidate view did not verify.
    Verify {
        /// Exact candidate target that was refused.
        target: RecoveryNextHeadFinalizationTarget,
        /// Exact underlying verification failure.
        source: Box<RecoveryNextHeadFinalizationStorageError>,
    },
    /// Synchronizing or reverifying the exact candidate returned an error before replacement.
    SynchronizeCandidate {
        /// Exact `head.next` evidence bound into the request.
        evidence: RecoveryStageEvidence,
        /// Exact underlying synchronization or verification failure.
        source: Box<RecoveryNextHeadFinalizationStorageError>,
    },
    /// Atomic replacement of `HEAD` by the exact candidate returned an error.
    /// This makes no claim that the capability had, or did not have, effects.
    Replace {
        /// Exact `head.next` evidence bound into the request.
        evidence: RecoveryStageEvidence,
        /// Exact underlying replacement failure.
        source: Box<RecoveryNextHeadFinalizationStorageError>,
    },
    /// The root directory could not be synchronized after replacement or retry.
    SynchronizeRoot {
        /// Candidate whose current state was not durably confirmed.
        target: RecoveryNextHeadFinalizationTarget,
        /// Replacement or already-current state established before the failed sync.
        /// This is not a durable receipt; root-directory durability is unconfirmed.
        outcome: RecoveryNextHeadFinalizationOutcome,
        /// Exact underlying synchronization failure.
        source: io::Error,
    },
}

impl fmt::Display for RecoveryNextHeadFinalizationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Verify { target, source } => write!(
                formatter,
                "failed to verify recovery head generation {}: {source}",
                target.generation().get()
            ),
            Self::SynchronizeCandidate { evidence, source } => write!(
                formatter,
                "failed to synchronize {} evidence before finalization: {source}",
                evidence.stage()
            ),
            Self::Replace { evidence, source } => write!(
                formatter,
                "replacement of HEAD by {} stopped (effects unconfirmed): {source}",
                evidence.stage()
            ),
            Self::SynchronizeRoot {
                target,
                outcome,
                source,
            } => write!(
                formatter,
                "failed to synchronize recovery head generation {} after {outcome:?} (durability unconfirmed): {source}",
                target.generation().get()
            ),
        }
    }
}

impl Error for RecoveryNextHeadFinalizationError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Verify { source, .. }
            | Self::SynchronizeCandidate { source, .. }
            | Self::Replace { source, .. } => Some(source.as_ref()),
            Self::SynchronizeRoot { source, .. } => Some(source),
        }
    }
}
