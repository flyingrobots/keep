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
/// The child is polled before each attempt, so an attempt made after the
/// child has exited is final: whatever it queued has arrived. A child that
/// exits without connecting is [`DurabilityCrashMatrixError::ChildExitedEarly`];
/// one that connects and closes the connection is the read's end-of-file
/// error.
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
            Ok((stream, _address)) => return read_ready(stream, child, idle),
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
    child: &mut Child,
    mut idle: impl FnMut() -> Result<(), DurabilityCrashMatrixError>,
) -> Result<UnixStream, DurabilityCrashMatrixError> {
    stream
        .set_nonblocking(true)
        .map_err(|source| DurabilityCrashMatrixError::io("configure child readiness", source))?;
    let mut signal = [0_u8; 1];
    loop {
        let exited = child_exited(child)?;
        match stream.read_exact(&mut signal) {
            Ok(()) if signal == [READY] => return Ok(stream),
            Ok(()) => {
                return Err(DurabilityCrashMatrixError::InvalidReadinessSignal {
                    observed: signal[0],
                });
            }
            Err(source) if source.kind() == io::ErrorKind::WouldBlock && exited => {
                return Err(DurabilityCrashMatrixError::ChildExitedEarly);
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
