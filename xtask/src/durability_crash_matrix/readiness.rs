//! This module owns the parent's side of the crash child's readiness handshake.
//!
//! The child connects to the parent's Unix socket and sends one [`READY`]
//! byte. Every wait here is bounded by one deadline, [`DEADLINE`], fixed when
//! the child is spawned.

use std::io::{self, Read};
use std::os::unix::net::{UnixListener, UnixStream};
use std::process::Child;
use std::time::{Duration, Instant};

use super::DurabilityCrashMatrixError;

/// The bound on a crash child's whole life, from spawn to termination.
pub(super) const DEADLINE: Duration = Duration::from_secs(10);
const READY: u8 = b'r';

/// Returns the deadline for a child spawned now.
///
/// # Errors
///
/// Returns [`DurabilityCrashMatrixError::Timeout`] when the clock cannot
/// represent it.
pub(super) fn deadline() -> Result<Instant, DurabilityCrashMatrixError> {
    Instant::now()
        .checked_add(DEADLINE)
        .ok_or(DurabilityCrashMatrixError::Timeout { duration: DEADLINE })
}

/// Waits for the child to connect and signal readiness.
///
/// The child is polled before each accept, so an accept made after the child
/// has exited is final: a connection it made has been queued. A child that
/// exits without connecting is [`DurabilityCrashMatrixError::ChildExitedEarly`].
///
/// Once a connection is accepted, the child's exit decides nothing. The
/// child's exit does not prove its end of the connection is closed: on Linux
/// a concurrent spawn's child inherits that descriptor until its `exec`
/// closes it, so the end-of-file can arrive after the exit is observed. The
/// read therefore waits for the readiness byte or the end-of-file, until the
/// deadline, and a connection closed without the byte is always the read's
/// end-of-file error, whichever of the two the parent observes first. A
/// process that keeps the connection open after the child exits ends the
/// wait at the deadline.
///
/// # Errors
///
/// Returns the first readiness failure, or a timeout at the deadline.
pub(super) fn wait_for_ready(
    listener: &UnixListener,
    child: &mut Child,
    deadline: Instant,
) -> Result<UnixStream, DurabilityCrashMatrixError> {
    wait_for_ready_with(listener, child, || idle_until(deadline))
}

/// Runs the handshake, calling `idle` whenever the next attempt would block.
///
/// `idle` returns an error to end the wait; [`wait_for_ready`] passes one
/// that admits the deadline and yields.
fn wait_for_ready_with(
    listener: &UnixListener,
    child: &mut Child,
    mut idle: impl FnMut() -> Result<(), DurabilityCrashMatrixError>,
) -> Result<UnixStream, DurabilityCrashMatrixError> {
    loop {
        let exited = child_exited(child)?;
        match listener.accept() {
            Ok((stream, _address)) => return read_ready(stream, idle),
            Err(source) if source.kind() == io::ErrorKind::WouldBlock && exited => {
                return Err(DurabilityCrashMatrixError::ChildExitedEarly);
            }
            Err(source) if source.kind() == io::ErrorKind::WouldBlock => idle()?,
            Err(source) => {
                return Err(DurabilityCrashMatrixError::io(
                    "accept crash-child readiness",
                    source,
                ));
            }
        }
    }
}

fn read_ready(
    mut stream: UnixStream,
    mut idle: impl FnMut() -> Result<(), DurabilityCrashMatrixError>,
) -> Result<UnixStream, DurabilityCrashMatrixError> {
    stream
        .set_nonblocking(true)
        .map_err(|source| DurabilityCrashMatrixError::io("configure child readiness", source))?;
    let mut signal = [0_u8; 1];
    loop {
        match stream.read_exact(&mut signal) {
            Ok(()) if signal == [READY] => return Ok(stream),
            Ok(()) => {
                return Err(DurabilityCrashMatrixError::InvalidReadinessSignal {
                    observed: signal[0],
                });
            }
            Err(source) if source.kind() == io::ErrorKind::WouldBlock => idle()?,
            Err(source) => {
                return Err(DurabilityCrashMatrixError::io(
                    "read crash-child readiness",
                    source,
                ));
            }
        }
    }
}

/// Gives a child that failed readiness until the deadline to exit by itself.
///
/// A failing child closes its readiness connection before it writes its
/// cause and exits. Killing it at the connection's end-of-file would discard
/// that cause, so the parent waits; the caller still kills the process group
/// afterwards. A polling failure ends the wait early: the caller's reap then
/// reports the authoritative status or its error.
pub(super) fn await_exit(child: &mut Child, deadline: Instant) {
    while !matches!(child.try_wait(), Ok(Some(_)) | Err(_)) && Instant::now() < deadline {
        std::thread::yield_now();
    }
}

fn child_exited(child: &mut Child) -> Result<bool, DurabilityCrashMatrixError> {
    child
        .try_wait()
        .map(|status| status.is_some())
        .map_err(|source| DurabilityCrashMatrixError::io("poll crash child", source))
}

/// Refuses at the deadline; otherwise yields before the next attempt.
fn idle_until(deadline: Instant) -> Result<(), DurabilityCrashMatrixError> {
    if Instant::now() >= deadline {
        Err(DurabilityCrashMatrixError::Timeout { duration: DEADLINE })
    } else {
        std::thread::yield_now();
        Ok(())
    }
}

#[cfg(test)]
#[path = "readiness/tests.rs"]
mod tests;

/// Retention sends the coordinate from the reached storage hook, before the
/// supervisor terminates the process. A malformed frame is a readiness failure.
pub(super) fn confirm(
    stream: &mut UnixStream,
    case: xtask::DurabilityCrashCase,
    deadline: Instant,
    evidence: Option<&mut super::evidence::Attempt<'_>>,
) -> Result<(), DurabilityCrashMatrixError> {
    let expected = super::child::marker(case);
    let mut observed = Vec::new();
    let mut byte = [0; 1];
    while observed.len() < 64 {
        match stream.read_exact(&mut byte) {
            Ok(()) => {
                observed.extend_from_slice(&byte);
                if byte == [b'\n'] {
                    break;
                }
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => idle_until(deadline)?,
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => break,
            Err(error) => {
                return Err(DurabilityCrashMatrixError::io(
                    "read reached boundary",
                    error,
                ));
            }
        }
    }
    if let Some(attempt) = evidence {
        attempt.reached(&observed)?;
    }
    if observed != expected {
        return Err(DurabilityCrashMatrixError::artifact_bytes(
            "reached boundary",
            &expected,
            &observed,
        ));
    }
    Ok(())
}
