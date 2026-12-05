//! This module owns one profiled test launch and its outcome classification.

use std::env;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::bounded_process::{self, ProcessError, ProcessOutput};
use crate::test_directory::TestDirectory;

use super::address_space_ceiling::MemoryCeiling;
use super::error::ResourceProfileError;
use super::profile_limits::ProfileLimits;
use super::stage;

/// The marker every profiled child observes in its otherwise reviewed environment.
const PROFILE_MARKER: &str = "KEEP_RESOURCE_PROFILE";
const PROCESS: &str = "profiled test";
/// The Rust runtime's report of an allocation the operating system refused.
const REFUSED_ALLOCATION: &[u8] = b"memory allocation of ";

/// One libtest test selected by exact name in one test executable.
pub(crate) struct ProfiledTest<'test> {
    /// The libtest executable that contains the test.
    pub(crate) executable: &'test Path,
    /// The exact libtest name.
    pub(crate) name: &'test str,
    /// The directory the test starts in.
    pub(crate) working_directory: &'test Path,
}

/// Runs one test as its own bounded child under the declared limits.
///
/// The child starts in a dedicated process group, in an empty scratch
/// directory this call creates and removes, with only the reviewed
/// environment. The deadline covers the whole child and its output; on expiry
/// the process group is killed. A declared ceiling is applied by the stage
/// before the test executable starts and refuses where it cannot be applied.
///
/// # Errors
///
/// Returns the typed limit that stopped the test, the test's own failure with
/// its retained output, or the launcher's own failure.
pub(crate) fn launch(
    test: &ProfiledTest<'_>,
    limits: ProfileLimits,
) -> Result<(), ResourceProfileError> {
    limits.ceiling().admit_platform()?;
    let scratch = TestDirectory::create("resource-profile").map_err(|source| {
        ResourceProfileError::Runner {
            action: "create the profiled scratch directory",
            source,
        }
    })?;
    let outcome = run(test, limits, scratch.path());
    let removal = scratch
        .close()
        .map_err(|source| ResourceProfileError::Runner {
            action: "remove the profiled scratch directory",
            source,
        });
    outcome.and(removal)
}

fn run(
    test: &ProfiledTest<'_>,
    limits: ProfileLimits,
    scratch: &Path,
) -> Result<(), ResourceProfileError> {
    let mut command = command(test, limits.ceiling(), scratch)?;
    match bounded_process::capture(PROCESS, &mut command, Some(limits.deadline())) {
        Ok(output) => classify(test.name, limits.ceiling(), &output),
        Err(ProcessError::Timeout { .. }) => Err(ResourceProfileError::DeadlineExceeded {
            test: test.name.to_owned(),
            deadline: limits.deadline(),
        }),
        Err(ProcessError::OutputLimit {
            stream, maximum, ..
        }) => Err(ResourceProfileError::OutputLimitExceeded {
            test: test.name.to_owned(),
            stream,
            maximum,
        }),
        Err(source) => Err(ResourceProfileError::TestProcess {
            test: test.name.to_owned(),
            source,
        }),
    }
}

fn command(
    test: &ProfiledTest<'_>,
    ceiling: MemoryCeiling,
    scratch: &Path,
) -> Result<Command, ResourceProfileError> {
    let stage = env::current_exe().map_err(|source| ResourceProfileError::Runner {
        action: "resolve the stage executable",
        source,
    })?;
    let path = env::var_os("PATH")
        .ok_or(ResourceProfileError::EnvironmentUnavailable { variable: "PATH" })?;
    let mut command = Command::new(stage);
    command
        .arg(stage::COMMAND)
        .arg(ceiling.argument())
        .arg(test.executable)
        .args(["--exact", test.name])
        .current_dir(test.working_directory)
        .env_clear()
        .env("LC_ALL", "C")
        .env("PATH", path)
        .env(PROFILE_MARKER, "1")
        .env("TMPDIR", scratch)
        .stdin(Stdio::null());
    Ok(command)
}

fn classify(
    test: &str,
    ceiling: MemoryCeiling,
    output: &ProcessOutput,
) -> Result<(), ResourceProfileError> {
    if output.succeeded {
        return if reports_pass(&output.stdout, test) {
            Ok(())
        } else {
            Err(ResourceProfileError::NoTestExecuted {
                test: test.to_owned(),
            })
        };
    }
    if let MemoryCeiling::AddressSpace(ceiling) = ceiling
        && output.code.is_none()
        && contains(&output.stderr, REFUSED_ALLOCATION)
    {
        return Err(ResourceProfileError::MemoryCeilingExceeded {
            test: test.to_owned(),
            ceiling,
        });
    }
    Err(ResourceProfileError::TestFailed {
        test: test.to_owned(),
        code: output.code,
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}

/// Requires libtest's own per-test line, so a filter that selects nothing
/// cannot pass as an admitted test.
fn reports_pass(stdout: &[u8], test: &str) -> bool {
    let witness = format!("test {test} ... ok");
    stdout
        .split(|byte| *byte == b'\n')
        .any(|line| line == witness.as_bytes())
}

fn contains(stream: &[u8], pattern: &[u8]) -> bool {
    stream
        .windows(pattern.len())
        .any(|window| window == pattern)
}
