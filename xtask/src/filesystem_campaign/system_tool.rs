//! This module owns bounded execution of the system tools that make, mount
//! and unmount an image.
//!
//! Only `sudo -n` runs with privileges, and only for `mount`, `install` and
//! `umount`, and for `true` as a check. Making a filesystem inside an owned image needs none.

use std::ffi::OsStr;
use std::process::Command;
use std::time::Duration;

use super::error::{FilesystemCampaignError as Error, Unavailability};
use crate::bounded_process::{ProcessError, ProcessOutput, capture, run_to_end, run_until};

pub(super) const TOOL_DEADLINE: Duration = Duration::from_mins(1);
/// Where the tools are looked up. An ordinary user's `PATH` often lacks the
/// `sbin` directories, and the caller's must not choose what runs as root.
const TOOL_PATH: &str = "/usr/sbin:/usr/bin:/sbin:/bin";
const SUDO: &str = "sudo";

/// Runs `program` as the calling user.
pub(super) fn run(
    program: &'static str,
    arguments: impl IntoIterator<Item = impl AsRef<OsStr>>,
) -> Result<(), Error> {
    let mut command = Command::new(program);
    command.args(arguments);
    let outcome = capture(program, isolated(&mut command), Some(TOOL_DEADLINE));
    admit(program, program, outcome)
}

/// Runs `program` as root to its end, without ever prompting for a password.
///
/// The caller may not kill what `sudo` started. A tool that outlived this call
/// could act after the release: a late `install -d` makes the removed workspace
/// again, owned by root. So neither a deadline nor the first signal ends the
/// wait. A second signal ends this process and leaves the tool running. When
/// `sudo` does not end with code 0, the tool counts as running for as long as its
/// error output is open; a tool that had closed it is not seen.
pub(super) fn run_privileged(
    program: &'static str,
    arguments: impl IntoIterator<Item = impl AsRef<OsStr>>,
) -> Result<(), Error> {
    let mut command = privileged(program, arguments);
    admit(SUDO, program, run_to_end(program, isolated(&mut command)))
}

/// Runs `program` as root and stops waiting for it after `deadline`.
///
/// Only for a check that changes nothing, before there is anything to release:
/// what `sudo` started may outlive this call.
pub(super) fn check_privileged(
    program: &'static str,
    arguments: impl IntoIterator<Item = impl AsRef<OsStr>>,
    deadline: Duration,
) -> Result<(), Error> {
    let mut command = privileged(program, arguments);
    let outcome = run_until(SUDO, isolated(&mut command), deadline);
    admit(SUDO, program, outcome)
}

fn privileged(program: &str, arguments: impl IntoIterator<Item = impl AsRef<OsStr>>) -> Command {
    let mut command = Command::new(SUDO);
    command.arg("-n").arg(program).args(arguments);
    command
}

fn isolated(command: &mut Command) -> &mut Command {
    command
        .env_clear()
        .env("PATH", TOOL_PATH)
        .env("LC_ALL", "C")
}

fn admit(
    executable: &'static str,
    program: &'static str,
    outcome: Result<ProcessOutput, ProcessError>,
) -> Result<(), Error> {
    let output = outcome.map_err(|source| {
        if source.is_not_found() {
            Error::Unavailable(Unavailability::MissingTool(executable))
        } else {
            Error::Process(source)
        }
    })?;
    if output.succeeded {
        return Ok(());
    }
    Err(Error::ToolFailed {
        program,
        code: output.code,
        diagnostic: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
    })
}
