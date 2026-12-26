//! This module owns the laws that make the readiness diagnostic independent of
//! the order in which the parent observes a closed connection and the child's
//! exit.
//!
//! The connection's far end is held by the test, not by the child, so the
//! test decides when the end-of-file arrives relative to the observed exit.
//! Another process can hold that end in the same way: on Linux, a concurrent
//! spawn's child inherits every descriptor until its `exec` closes them.

use std::collections::VecDeque;
use std::error::Error;
use std::io;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{Child, Command, Stdio};

use super::{DEADLINE, deadline, idle_until, wait_for_ready_with};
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

/// The copies of the "child's" end of the connection the test holds.
#[derive(Clone, Copy)]
enum FarEnd {
    /// One copy, closed on the parent's first idle.
    Single,
    /// That copy and a duplicate of it, closed one idle apart.
    WithLateCopy,
}

/// Runs the handshake against `child` over a connection the test holds open.
///
/// The parent accepts the connection at once. Each time the parent idles,
/// the test closes its oldest remaining copy; once none remain, the parent
/// idles under the real deadline, so an end-of-file delayed by a copy held
/// elsewhere still arrives. The first idle comes after the parent has polled
/// the child and found the read blocked. Returns the readiness error and how
/// many times the parent idled.
fn readiness_error(
    child: &mut Child,
    far_end: FarEnd,
) -> Result<(DurabilityCrashMatrixError, usize), Box<dyn Error>> {
    let directory = TestDirectory::create_in(Path::new(SOCKET_ROOT), "crash-readiness-order")?;
    let socket = directory.path().join("ready.sock");
    let listener = listener(&socket)?;
    let first = UnixStream::connect(&socket)?;
    let mut copies = VecDeque::new();
    if matches!(far_end, FarEnd::WithLateCopy) {
        copies.push_back(first.try_clone()?);
    }
    copies.push_front(first);
    let deadline = deadline()?;
    let mut idled = 0_usize;
    let outcome = wait_for_ready_with(&listener, child, || {
        idled = idled
            .checked_add(1)
            .ok_or(DurabilityCrashMatrixError::Timeout { duration: DEADLINE })?;
        copies
            .pop_front()
            .map_or_else(|| idle_until(deadline), drop_copy)
    });
    drop(listener);
    directory.close()?;
    let error = outcome
        .err()
        .ok_or("the parent admitted readiness from a connection that sent nothing")?;
    Ok((error, idled))
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "matches the idle step's signature"
)]
fn drop_copy(copy: UnixStream) -> Result<(), DurabilityCrashMatrixError> {
    drop(copy);
    Ok(())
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

    let (readiness, idled) = readiness_error(&mut child, FarEnd::Single)?;

    assert_read_reached_end_of_file(&readiness);
    assert!(idled >= 1, "the parent never idled");
    Ok(())
}

/// The child blocks on its standard input, which the test holds, so it is
/// still running when the end-of-file arrives.
#[test]
fn a_connection_closed_before_the_child_exits_reports_the_read_end_of_file()
-> Result<(), Box<dyn Error>> {
    let mut child = shell_child("read -r line")?;

    let outcome = readiness_error(&mut child, FarEnd::Single);
    let running = child.try_wait()?.is_none();
    child.kill()?;
    child.wait()?;
    let (readiness, idled) = outcome?;

    assert!(running, "the child exited before the parent read");
    assert_read_reached_end_of_file(&readiness);
    assert!(idled >= 1, "the parent never idled");
    Ok(())
}

/// After the child has exited, a duplicate of its end keeps the connection
/// open one idle longer, as a concurrent spawn's inherited descriptor does.
#[test]
fn a_copy_closed_after_the_child_exits_still_yields_the_read_end_of_file()
-> Result<(), Box<dyn Error>> {
    let mut child = shell_child("exit 4")?;
    child.wait()?;

    let (readiness, idled) = readiness_error(&mut child, FarEnd::WithLateCopy)?;

    assert_read_reached_end_of_file(&readiness);
    // The read stayed blocked after the first copy closed.
    assert!(idled >= 2, "the parent idled only {idled} times");
    Ok(())
}

#[test]
fn wrong_retention_coordinate_refuses_the_protocol_handshake()
-> Result<(), Box<dyn std::error::Error>> {
    use std::io::Write;
    use xtask::{
        DurabilityCrashCase, DurabilityCrashPoint as Point, DurabilityCrashPosition as Position,
    };
    let case = DurabilityCrashCase::new(Point::ReplaceRetentionHead, Position::After, None)?;
    let (mut sender, mut receiver) = std::os::unix::net::UnixStream::pair()?;
    receiver.set_nonblocking(true)?;
    sender.write_all(b"KEEP-CRASH-048\tbefore\n")?;
    assert!(matches!(
        super::confirm(&mut receiver, case, super::deadline()?, None),
        Err(super::DurabilityCrashMatrixError::ArtifactBytesMismatch { .. })
    ));
    sender.write_all(b"KEEP-CRASH-048\tafter\n")?;
    super::confirm(&mut receiver, case, super::deadline()?, None)?;
    Ok(())
}
