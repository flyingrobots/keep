//! This module owns running `hdiutil` and reporting an invocation that failed.
//!
//! A failure carries the arguments and what `hdiutil` wrote to standard error, so a
//! hosted log names the refused operation and the reason the system gave.

use std::{
    ffi::{OsStr, OsString},
    fmt, io,
    process::{Command, ExitStatus},
};

/// An `hdiutil` invocation that did not succeed.
#[derive(Debug)]
pub(super) struct HdiutilFailure {
    /// The arguments after the program name.
    pub(super) arguments: Vec<OsString>,
    /// Whether the program ran, and what it reported.
    pub(super) cause: HdiutilFailureCause,
}

/// How an `hdiutil` invocation failed.
#[derive(Debug)]
pub(super) enum HdiutilFailureCause {
    /// The program could not be started.
    NotStarted(io::Error),
    /// The program ran and reported failure.
    Refused {
        /// Its exit status.
        status: ExitStatus,
        /// Everything it wrote to standard error.
        stderr: String,
    },
}

impl fmt::Display for HdiutilFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "hdiutil")?;
        for argument in &self.arguments {
            write!(formatter, " {}", argument.display())?;
        }
        match &self.cause {
            HdiutilFailureCause::NotStarted(source) => {
                write!(formatter, " did not start: {source}")
            }
            HdiutilFailureCause::Refused { status, stderr } => {
                write!(formatter, " failed with {status}: {}", stderr.trim_end())
            }
        }
    }
}

impl HdiutilFailure {
    /// The exit status `hdiutil detach` reports for a busy volume or device: `EBUSY`.
    pub(super) const BUSY_EXIT: i32 = 16;

    /// Whether `hdiutil` ran and exited with the busy status.
    pub(super) fn is_busy(&self) -> bool {
        matches!(
            &self.cause,
            HdiutilFailureCause::Refused { status, .. } if status.code() == Some(Self::BUSY_EXIT)
        )
    }
}

impl std::error::Error for HdiutilFailure {}

/// Runs `hdiutil` and returns what it wrote to standard output.
///
/// # Errors
///
/// Returns the arguments with the start failure, or with the exit status and
/// standard error of a run that reported failure.
pub(super) fn output(arguments: &[&OsStr]) -> Result<String, HdiutilFailure> {
    let failure = |cause| HdiutilFailure {
        arguments: arguments.iter().map(OsString::from).collect(),
        cause,
    };
    let finished = Command::new("/usr/bin/hdiutil")
        .args(arguments)
        .output()
        .map_err(|source| failure(HdiutilFailureCause::NotStarted(source)))?;
    if finished.status.success() {
        return Ok(String::from_utf8_lossy(&finished.stdout).into_owned());
    }
    Err(failure(HdiutilFailureCause::Refused {
        status: finished.status,
        stderr: String::from_utf8_lossy(&finished.stderr).into_owned(),
    }))
}

/// Runs `hdiutil` for its effect.
///
/// # Errors
///
/// As [`output`].
pub(super) fn run(arguments: &[&OsStr]) -> Result<(), HdiutilFailure> {
    output(arguments).map(drop)
}
