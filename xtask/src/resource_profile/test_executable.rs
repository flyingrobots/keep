//! This module owns building, identifying and listing one libtest executable.

#[expect(
    clippy::duplicate_mod,
    reason = "cargo's artifact report is admitted by the repository's one duplicate-refusing JSON parser"
)]
#[path = "../documentation_integrity/node_toolchain/unique_json.rs"]
mod unique_json;

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use serde_json::Value;

use crate::bounded_process::{self, CaptureLimits, ProcessOutput};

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
        return Err(refused(format!(
            "cargo failed to build it: {}",
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    reported_executable(&output.stdout, target.name)
}

/// Selects the one test executable Cargo's artifact report names for a target.
pub(super) fn reported_executable(
    report: &[u8],
    target: &str,
) -> Result<PathBuf, ResourceProfileError> {
    let report = std::str::from_utf8(report)
        .map_err(|_| refused(String::from("cargo's artifact report is not UTF-8")))?;
    let mut executables = Vec::new();
    for line in report.lines().filter(|line| !line.is_empty()) {
        let message = unique_json::parse(line)
            .map_err(|source| refused(format!("cargo's artifact report is malformed: {source}")))?;
        if let Some(executable) = test_executable(&message, target) {
            executables.push(PathBuf::from(executable));
        }
    }
    match (executables.pop(), executables.is_empty()) {
        (Some(executable), true) => Ok(executable),
        (Some(_), false) => Err(refused(format!(
            "cargo reported more than one test executable for `{target}`"
        ))),
        (None, _) => Err(refused(format!(
            "cargo reported no test executable for `{target}`"
        ))),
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
    listed_tests(&output)
}

fn listed_tests(output: &ProcessOutput) -> Result<Vec<String>, ResourceProfileError> {
    if !output.succeeded {
        return Err(refused(String::from("it refused to list its tests")));
    }
    let listing = std::str::from_utf8(&output.stdout)
        .map_err(|_| refused(String::from("its test listing is not UTF-8")))?;
    Ok(listing
        .lines()
        .filter_map(|line| line.strip_suffix(LISTED_TEST_SUFFIX))
        .map(str::to_owned)
        .collect())
}

const fn refused(reason: String) -> ResourceProfileError {
    ResourceProfileError::TestExecutable { reason }
}
