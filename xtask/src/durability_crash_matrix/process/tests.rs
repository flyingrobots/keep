//! This module owns regression laws for crash children that die before readiness.
//!
//! Each child is `/bin/sh` with a cleared environment, so these laws do not
//! depend on the host's temporary directory, platform admission or locale.

use std::error::Error;
use std::io;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{Command, Stdio};

use super::{await_readiness, listener};
use crate::durability_crash_matrix::DurabilityCrashMatrixError;
use crate::test_directory::TestDirectory;

/// More than any platform's pipe capacity, so an undrained pipe would block.
const FLOOD_BYTES: &str = "1048576";

fn shell(script: &str) -> Command {
    let mut command = Command::new("/bin/sh");
    command
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("LC_ALL", "C")
        .arg("-c")
        .arg(script)
        .stdin(Stdio::null())
        .stdout(Stdio::null());
    command
}

fn readiness_refusal(
    command_for: impl FnOnce(&Path) -> Result<Command, io::Error>,
) -> Result<DurabilityCrashMatrixError, Box<dyn Error>> {
    let directory = TestDirectory::create("crash-readiness-law")?;
    let socket = directory.path().join("ready.sock");
    let listener = listener(&socket)?;
    let command = command_for(&socket)?;
    let outcome = await_readiness(&listener, command);
    drop(listener);
    directory.close()?;
    outcome
        .err()
        .ok_or_else(|| io::Error::other("the child unexpectedly signalled readiness").into())
}

#[test]
fn a_child_exiting_before_it_connects_reports_its_exit_code_and_stderr()
-> Result<(), Box<dyn Error>> {
    let error = readiness_refusal(|_socket| {
        Ok(shell(
            "printf 'synthetic cause before connection\\n' >&2; exit 3",
        ))
    })?;

    let rendered = error.to_string();
    assert!(rendered.contains("exited with code 3"), "{rendered}");
    assert!(
        rendered.contains("synthetic cause before connection"),
        "{rendered}"
    );
    Ok(())
}

#[test]
fn a_child_closing_its_connection_before_readiness_reports_the_read_error_signal_and_stderr()
-> Result<(), Box<dyn Error>> {
    let error = readiness_refusal(|socket| {
        let stream = UnixStream::connect(socket)?;
        let mut command = shell(
            "printf 'synthetic cause after connection\\n' >&2; exec 1>&-; read -r line; exit 6",
        );
        command
            .stdout(Stdio::from(OwnedFd::from(stream)))
            .stdin(Stdio::piped());
        Ok(command)
    })?;

    let rendered = error.to_string();
    assert!(
        rendered.contains("cannot read crash-child readiness: failed to fill whole buffer"),
        "{rendered}"
    );
    assert!(rendered.contains("terminated by signal 9"), "{rendered}");
    assert!(
        rendered.contains("synthetic cause after connection"),
        "{rendered}"
    );
    Ok(())
}

#[test]
fn an_oversized_stderr_is_drained_while_the_child_runs_and_retained_only_as_a_bounded_tail()
-> Result<(), Box<dyn Error>> {
    let error = readiness_refusal(|_socket| {
        Ok(shell(&format!(
            "head -c {FLOOD_BYTES} /dev/zero | tr '\\000' x >&2; \
             printf 'synthetic cause after flood\\n' >&2; exit 5"
        )))
    })?;

    let rendered = error.to_string();
    assert!(rendered.contains("exited with code 5"), "{rendered}");
    assert!(rendered.contains("truncated"), "{rendered}");
    assert!(
        rendered.contains("synthetic cause after flood"),
        "{rendered}"
    );
    Ok(())
}
