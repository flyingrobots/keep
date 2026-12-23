//! This module owns bounded execution of the system tools that make, mount
//! and unmount an image.
//!
//! Only `sudo -n` runs with privileges, and only for `mount`, `install` and
//! `umount`. Making a filesystem inside an owned image needs none.

use std::ffi::OsStr;
use std::process::Command;
use std::time::Duration;

use super::error::{FilesystemCampaignError as Error, Unavailability};
use crate::bounded_process::capture;

const TOOL_DEADLINE: Duration = Duration::from_mins(1);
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
    execute(program, program, &mut command)
}

/// Runs `program` as root, without ever prompting for a password.
pub(super) fn run_privileged(
    program: &'static str,
    arguments: impl IntoIterator<Item = impl AsRef<OsStr>>,
) -> Result<(), Error> {
    let mut command = Command::new(SUDO);
    command.arg("-n").arg(program).args(arguments);
    execute(SUDO, program, &mut command)
}

fn execute(
    executable: &'static str,
    program: &'static str,
    command: &mut Command,
) -> Result<(), Error> {
    command
        .env_clear()
        .env("PATH", TOOL_PATH)
        .env("LC_ALL", "C");
    let output = capture(program, command, Some(TOOL_DEADLINE)).map_err(|source| {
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
