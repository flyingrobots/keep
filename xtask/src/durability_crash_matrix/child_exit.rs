//! This module owns how a crash child that never signalled readiness ended.

use std::fmt;
use std::io;
use std::os::unix::process::ExitStatusExt;
use std::process::ExitStatus;

use super::DurabilityCrashMatrixError;

/// The observed end of a crash child, or why it could not be observed.
pub(crate) enum ChildExit {
    /// The child exited by itself with this code.
    Exited {
        /// The platform exit code.
        code: i32,
    },
    /// The child was ended by this signal, its own or the parent's `SIGKILL`.
    Signaled {
        /// The platform signal number.
        signal: i32,
    },
    /// Terminating or reaping the child failed, so no status exists.
    Unobserved {
        /// The termination or reaping failure.
        source: Box<DurabilityCrashMatrixError>,
    },
}

impl ChildExit {
    /// Classifies the result of terminating and reaping the child.
    pub(super) fn from_wait(result: Result<ExitStatus, DurabilityCrashMatrixError>) -> Self {
        match result {
            Ok(status) => match (status.code(), status.signal()) {
                (Some(code), _) => Self::Exited { code },
                (None, Some(signal)) => Self::Signaled { signal },
                (None, None) => Self::Unobserved {
                    source: Box::new(DurabilityCrashMatrixError::io(
                        "classify crash-child exit status",
                        io::Error::other(format!("status {status} has no code or signal")),
                    )),
                },
            },
            Err(source) => Self::Unobserved {
                source: Box::new(source),
            },
        }
    }
}

impl fmt::Display for ChildExit {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Exited { code } => write!(formatter, "the child exited with code {code}"),
            Self::Signaled { signal } => {
                write!(formatter, "the child was terminated by signal {signal}")
            }
            Self::Unobserved { source } => {
                write!(
                    formatter,
                    "the child's exit status is unavailable: {source}"
                )
            }
        }
    }
}
