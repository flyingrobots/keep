//! This module owns building, identifying and listing one libtest executable.

#[expect(
    clippy::duplicate_mod,
    reason = "cargo's artifact report is admitted by the repository's one duplicate-refusing JSON parser"
)]
#[path = "../documentation_integrity/node_toolchain/unique_json.rs"]
mod unique_json;

use std::error::Error;
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use serde_json::Value;

use crate::bounded_process::{self, CaptureLimits, ProcessOutput};
use crate::diagnostic::escaped_controls;

use super::error::ResourceProfileError;

const BUILD_DEADLINE: Duration = Duration::from_mins(30);
/// Cargo reports every artifact of the dependency graph on standard output.
const BUILD_LIMITS: CaptureLimits = CaptureLimits::new(16_777_216, 1_048_576);
const LIST_DEADLINE: Duration = Duration::from_mins(1);
const LISTED_TEST_SUFFIX: &str = ": test";

/// One Cargo test target whose libtest executable holds profiled tests.
pub(crate) struct TestTarget {
    /// The workspace package that owns the target.
    pub(crate) package: &'static str,
    /// Cargo's target selector, such as `--bin` or `--test`.
    pub(crate) selector: &'static str,
    /// The target name.
    pub(crate) name: &'static str,
}

/// Why a profiled test executable could not be built, identified or listed.
pub(crate) enum TestExecutableRefusal {
    /// Cargo's artifact report names more than one test executable.
    Ambiguous { target: String },
    /// Cargo exited unsuccessfully; its bounded standard error is retained.
    BuildFailed { stderr: String },
    /// The executable exited unsuccessfully when asked to list its tests.
    ListingFailed { code: Option<i32> },
    /// One artifact-report line is not duplicate-free JSON.
    MalformedReport { source: serde_json::Error },
    /// Cargo's artifact report names no test executable for the target.
    Missing { target: String },
    /// A stream that must be UTF-8 is not.
    NotUnicode { stream: &'static str },
}

impl fmt::Display for TestExecutableRefusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ambiguous { target } => {
                formatter.write_str("cargo reported more than one test executable for `")?;
                escaped_controls(formatter, target)?;
                formatter.write_str("`")
            }
            Self::BuildFailed { stderr } => {
                write!(
                    formatter,
                    "cargo failed to build the profiled test executable\n{stderr}"
                )
            }
            Self::ListingFailed { code } => write!(
                formatter,
                "the profiled test executable refused to list its tests (exit code {code:?})"
            ),
            Self::MalformedReport { source } => {
                write!(formatter, "cargo's artifact report is malformed: {source}")
            }
            Self::Missing { target } => {
                formatter.write_str("cargo reported no test executable for `")?;
                escaped_controls(formatter, target)?;
                formatter.write_str("`")
            }
            Self::NotUnicode { stream } => write!(formatter, "{stream} is not UTF-8"),
        }
    }
}

impl TestExecutableRefusal {
    /// Returns the preserved parser failure, when one exists.
    pub(super) fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::MalformedReport { source } => Some(source),
            Self::Ambiguous { .. }
            | Self::BuildFailed { .. }
            | Self::ListingFailed { .. }
            | Self::Missing { .. }
            | Self::NotUnicode { .. } => None,
        }
    }
}

/// Builds the target's debug test executable and returns its exact path.
///
/// The build runs Cargo with the locked dependency graph and the caller's
/// environment; it is not profiled. Cargo's JSON artifact report must name
/// exactly one test executable for the target.
pub(crate) fn build(
    repository_root: &Path,
    target: &TestTarget,
) -> Result<PathBuf, ResourceProfileError> {
    let mut command = Command::new(env!("CARGO"));
    command
        .args(["test", "--locked", "--no-run", "--message-format=json"])
        .args(["--package", target.package, target.selector, target.name])
        .current_dir(repository_root)
        .stdin(Stdio::null());
    let output = bounded_process::capture_with_limits(
        "cargo",
        &mut command,
        Some(BUILD_DEADLINE),
        BUILD_LIMITS,
        Command::spawn,
    )
    .map_err(|source| ResourceProfileError::Process {
        action: "build the profiled test executable",
        source,
    })?;
    if !output.succeeded {
        return Err(TestExecutableRefusal::BuildFailed {
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        }
        .into());
    }
    Ok(reported_executable(&output.stdout, target.name)?)
}

/// Selects the one test executable Cargo's artifact report names for a target.
///
/// Every line must be duplicate-free JSON. A line counts when it is a
/// `compiler-artifact` for the named target built under the test profile and
/// carries an executable path; all other messages are ignored.
pub(super) fn reported_executable(
    report: &[u8],
    target: &str,
) -> Result<PathBuf, TestExecutableRefusal> {
    let report = std::str::from_utf8(report).map_err(|_| TestExecutableRefusal::NotUnicode {
        stream: "cargo's artifact report",
    })?;
    let mut executables = Vec::new();
    for line in report.lines().filter(|line| !line.is_empty()) {
        let message = unique_json::parse(line)
            .map_err(|source| TestExecutableRefusal::MalformedReport { source })?;
        if let Some(executable) = test_executable(&message, target) {
            executables.push(PathBuf::from(executable));
        }
    }
    match (executables.pop(), executables.is_empty()) {
        (Some(executable), true) => Ok(executable),
        (Some(_), false) => Err(TestExecutableRefusal::Ambiguous {
            target: target.to_owned(),
        }),
        (None, _) => Err(TestExecutableRefusal::Missing {
            target: target.to_owned(),
        }),
    }
}

fn test_executable<'message>(message: &'message Value, target: &str) -> Option<&'message str> {
    let is_test_artifact = message.get("reason")?.as_str()? == "compiler-artifact"
        && message.get("target")?.get("name")?.as_str()? == target
        && message.get("profile")?.get("test")?.as_bool()?;
    if is_test_artifact {
        message.get("executable")?.as_str()
    } else {
        None
    }
}

/// Lists every test the executable contains, by exact libtest name.
pub(crate) fn list(executable: &Path) -> Result<Vec<String>, ResourceProfileError> {
    let mut command = Command::new(executable);
    command
        .args(["--list", "--format", "terse"])
        .env_clear()
        .stdin(Stdio::null());
    let output = bounded_process::capture("test listing", &mut command, Some(LIST_DEADLINE))
        .map_err(|source| ResourceProfileError::Process {
            action: "list the profiled test executable",
            source,
        })?;
    Ok(listed_tests(&output)?)
}

fn listed_tests(output: &ProcessOutput) -> Result<Vec<String>, TestExecutableRefusal> {
    if !output.succeeded {
        return Err(TestExecutableRefusal::ListingFailed { code: output.code });
    }
    let listing =
        std::str::from_utf8(&output.stdout).map_err(|_| TestExecutableRefusal::NotUnicode {
            stream: "the test listing",
        })?;
    Ok(listing
        .lines()
        .filter_map(|line| line.strip_suffix(LISTED_TEST_SUFFIX))
        .map(str::to_owned)
        .collect())
}

impl From<TestExecutableRefusal> for ResourceProfileError {
    fn from(refusal: TestExecutableRefusal) -> Self {
        Self::TestExecutable(refusal)
    }
}

#[cfg(test)]
#[path = "test_executable_tests.rs"]
mod tests;
