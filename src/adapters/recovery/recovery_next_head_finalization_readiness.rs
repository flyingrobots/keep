//! This module owns revalidated next-head finalization readiness.

/// Observed current-state relationship to one finalization request.
///
/// This is a name observation under writer authority. It does not prove that
/// the root directory entry naming `HEAD` has been synchronized.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecoveryNextHeadFinalizationReadiness {
    /// Observed `HEAD` matches the request expectation and the candidate is ready.
    Ready,
    /// Observed `HEAD` already names the exact candidate coordinate.
    AlreadyFinalized,
}
