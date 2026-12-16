//! This module owns the laws that make the readiness diagnostic independent of
//! the order in which the parent observes a closed connection and the child's
//! exit.
//!
//! The connection's far end is held by the test, not by the child, so the
//! test decides when the end-of-file arrives relative to the observed exit.
//! Another process can hold that end in the same way: on Linux, a concurrent
//! spawn's child inherits every descriptor until its `exec` closes them.

use std::error::Error;
use std::io;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{Child, Command, Stdio};

use super::{DEADLINE, wait_for_ready_with};
use crate::durability_crash_matrix::DurabilityCrashMatrixError;
use crate::durability_crash_matrix::process::listener;
use crate::test_directory::TestDirectory;

/// A short, fixed parent for the readiness socket; see `process/tests.rs`.
const SOCKET_ROOT: &str = "/tmp";

/// A `/bin/sh` child running `script` with a cleared environment.
///
/// Its standard input is a pipe that the returned `Child` holds open.
fn shell_child(script: &str) -> Result<Child, io::Error> {
    Command::new("/bin/sh")
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .arg("-c")
        .arg(script)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
}

/// Runs the handshake against `child` over a connection the test holds open.
///
/// The parent accepts the connection at once. The test closes it the first
/// time the parent idles, which is after the parent has polled the child and
/// found the read blocked; any later idle ends the wait. Returns the
/// readiness error and how many times the parent idled.
fn readiness_error(
    child: &mut Child,
) -> Result<(DurabilityCrashMatrixError, usize), Box<dyn Error>> {
    let directory = TestDirectory::create_in(Path::new(SOCKET_ROOT), "crash-readiness-order")?;
    let socket = directory.path().join("ready.sock");
    let listener = listener(&socket)?;
    let mut far_end = Some(UnixStream::connect(&socket)?);
    let mut idled = 0_usize;
    let outcome = wait_for_ready_with(&listener, child, || {
        idled = idled
            .checked_add(1)
            .ok_or(DurabilityCrashMatrixError::Timeout { duration: DEADLINE })?;
        far_end
            .take()
            .map(drop)
            .ok_or(DurabilityCrashMatrixError::Timeout { duration: DEADLINE })
    });
    drop(listener);
    directory.close()?;
    let error = outcome
        .err()
        .ok_or("the parent admitted readiness from a connection that sent nothing")?;
    Ok((error, idled))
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

/// The child has exited and been reaped before the wait starts, so every poll
/// observes the exit while the connection is still open.
#[test]
fn an_exit_observed_before_the_connection_closes_reports_the_read_end_of_file()
-> Result<(), Box<dyn Error>> {
    let mut child = shell_child("exit 4")?;
    let status = child.wait()?;
    assert_eq!(status.code(), Some(4));

    let (readiness, idled) = readiness_error(&mut child)?;

    assert_read_reached_end_of_file(&readiness);
    assert_eq!(idled, 1);
    Ok(())
}

/// The child blocks on its standard input, which the test holds, so it is
/// still running when the end-of-file arrives.
#[test]
fn a_connection_closed_before_the_child_exits_reports_the_read_end_of_file()
-> Result<(), Box<dyn Error>> {
    let mut child = shell_child("read -r line")?;

    let outcome = readiness_error(&mut child);
    let running = child.try_wait()?.is_none();
    child.kill()?;
    child.wait()?;
    let (readiness, idled) = outcome?;

    assert!(running, "the child exited before the parent read");
    assert_read_reached_end_of_file(&readiness);
    assert_eq!(idled, 1);
    Ok(())
}
