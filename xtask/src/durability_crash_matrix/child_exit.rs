//! This module owns how a crash child that never signalled readiness ended.

use std::error::Error;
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

impl fmt::Debug for ChildExit {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, formatter)
    }
}

/// An unobserved exit is an error whose source is the termination or reaping
/// failure, so that failure stays reachable through [`Error::source`].
impl Error for ChildExit {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Unobserved { source } => Some(source.as_ref()),
            Self::Exited { .. } | Self::Signaled { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::io;

    use super::ChildExit;
    use crate::durability_crash_matrix::DurabilityCrashMatrixError;

    #[test]
    fn an_unobserved_exit_keeps_the_reap_failure_in_its_source_chain() {
        let exit = ChildExit::from_wait(Err(DurabilityCrashMatrixError::io(
            "reap crash child",
            io::Error::new(io::ErrorKind::Interrupted, "synthetic reap failure"),
        )));

        let root: &dyn Error = &exit;
        let reap_failure = std::iter::successors(Some(root), |&error| error.source())
            .find_map(|error| error.downcast_ref::<io::Error>());
        assert!(
            matches!(reap_failure, Some(source) if source.kind() == io::ErrorKind::Interrupted
                && source.to_string() == "synthetic reap failure"),
            "{exit}"
        );
    }

    #[test]
    fn an_observed_exit_has_no_source() {
        assert!(ChildExit::Exited { code: 3 }.source().is_none());
    }
}
