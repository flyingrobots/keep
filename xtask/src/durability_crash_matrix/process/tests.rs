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

use rustix::process::Signal;

use super::{await_readiness, listener, spawn, start_capture};
use crate::durability_crash_matrix::DurabilityCrashMatrixError;
use crate::durability_crash_matrix::child_diagnostic::{ChildDiagnostic, RETAINED_BYTES};
use crate::durability_crash_matrix::child_exit::ChildExit;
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

/// The readiness error, exit and captured diagnostic of a not-ready refusal.
type NotReady<'error> = (
    &'error DurabilityCrashMatrixError,
    &'error ChildExit,
    &'error ChildDiagnostic,
);

fn not_ready(error: &DurabilityCrashMatrixError) -> Result<NotReady<'_>, Box<dyn Error>> {
    match error {
        DurabilityCrashMatrixError::ChildNotReady {
            readiness,
            exit,
            diagnostic,
        } => match diagnostic {
            Ok(diagnostic) => Ok((readiness.as_ref(), exit, diagnostic)),
            Err(source) => Err(format!("standard error was not captured: {source}").into()),
        },
        other => Err(format!("expected a not-ready refusal, observed: {other}").into()),
    }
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
    let (readiness, exit, diagnostic) = not_ready(&error)?;
    assert!(
        matches!(readiness, DurabilityCrashMatrixError::ChildExitedEarly),
        "{readiness}"
    );
    assert!(matches!(exit, ChildExit::Exited { code: 3 }), "{exit}");
    assert_eq!(
        diagnostic.retained(),
        b"synthetic cause before connection\n"
    );
    assert!(!diagnostic.truncated());
    Ok(())
}

/// A shell child whose standard output is a live connection to the socket.
///
/// The connection is made before the child is spawned, so the parent's
/// listener already holds it; the child is its only remaining holder.
fn connected_shell(socket: &Path, script: &str) -> Result<Command, io::Error> {
    let stream = UnixStream::connect(socket)?;
    let mut command = shell(script);
    command.stdout(Stdio::from(OwnedFd::from(stream)));
    Ok(command)
}

fn assert_read_reached_end_of_file(readiness: &DurabilityCrashMatrixError) {
    assert!(
        matches!(
            readiness,
            DurabilityCrashMatrixError::Io {
                action: "read crash-child readiness",
                source,
            } if source.kind() == io::ErrorKind::UnexpectedEof
        ),
        "{readiness}"
    );
}

/// This is the order a real failing child follows: its readiness connection
/// closes when its protocol returns the error, before `main` writes the cause.
#[test]
fn a_child_closing_its_connection_then_exiting_reports_the_read_error_exit_code_and_stderr()
-> Result<(), Box<dyn Error>> {
    let error = readiness_refusal(|socket| {
        connected_shell(
            socket,
            "exec 1>&-; printf 'synthetic cause after connection\\n' >&2; exit 4",
        )
    })?;

    let rendered = error.to_string();
    assert!(
        rendered.contains("cannot read crash-child readiness: failed to fill whole buffer"),
        "{rendered}"
    );
    assert!(rendered.contains("exited with code 4"), "{rendered}");
    assert!(
        rendered.contains("synthetic cause after connection"),
        "{rendered}"
    );
    let (readiness, exit, diagnostic) = not_ready(&error)?;
    assert_read_reached_end_of_file(readiness);
    assert!(matches!(exit, ChildExit::Exited { code: 4 }), "{exit}");
    assert_eq!(diagnostic.retained(), b"synthetic cause after connection\n");
    Ok(())
}

/// The child blocks on its open standard input, which the parent's `Child`
/// holds, so only the deadline's process-group kill can end it.
#[test]
fn a_child_lingering_after_closing_its_connection_is_killed_at_the_deadline()
-> Result<(), Box<dyn Error>> {
    let error = readiness_refusal(|socket| {
        let mut command = connected_shell(
            socket,
            "printf 'synthetic cause before lingering\\n' >&2; exec 1>&-; read -r line",
        )?;
        command.stdin(Stdio::piped());
        Ok(command)
    })?;

    let (readiness, exit, diagnostic) = not_ready(&error)?;
    assert_read_reached_end_of_file(readiness);
    assert!(
        matches!(exit, ChildExit::Signaled { signal } if *signal == Signal::KILL.as_raw()),
        "{exit}"
    );
    assert_eq!(diagnostic.retained(), b"synthetic cause before lingering\n");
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
    let (readiness, exit, diagnostic) = not_ready(&error)?;
    // A harness that stopped reading would leave the child blocked on a full
    // pipe until the deadline killed it; exiting by itself proves the drain.
    assert!(
        matches!(readiness, DurabilityCrashMatrixError::ChildExitedEarly),
        "{readiness}"
    );
    assert!(matches!(exit, ChildExit::Exited { code: 5 }), "{exit}");
    let cause = b"synthetic cause after flood\n";
    let written = FLOOD_BYTES
        .parse::<u64>()?
        .checked_add(u64::try_from(cause.len())?)
        .ok_or("written length overflowed")?;
    assert_eq!(diagnostic.observed(), written);
    assert_eq!(diagnostic.retained().len(), RETAINED_BYTES);
    assert!(diagnostic.retained().ends_with(cause));
    assert!(diagnostic.truncated());
    Ok(())
}

/// A capture that cannot start still terminates and reaps the child, and the
/// refusal keeps both the capture error and the child's observed exit.
#[test]
fn a_capture_that_cannot_start_reports_its_error_and_the_reaped_child() -> Result<(), Box<dyn Error>>
{
    let mut command = shell("exit 0");
    command.stderr(Stdio::null());
    let (mut child, group) = spawn(command)?;
    let error = start_capture(group, &mut child)
        .err()
        .ok_or("a capture started on a child without a piped standard error")?;

    let rendered = error.to_string();
    assert!(
        rendered.contains("crash-child standard error was not piped"),
        "{rendered}"
    );
    assert!(
        rendered.contains("the child exited with code 0"),
        "{rendered}"
    );
    Ok(())
}
