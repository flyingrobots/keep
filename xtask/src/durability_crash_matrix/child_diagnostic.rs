//! This module owns the bounded capture of a crash child's standard error.
//!
//! The parent pipes the child's standard error and reads it on a dedicated
//! thread from the moment the child starts. Reading while the child runs is
//! what prevents a deadlock: a child that fills the pipe would otherwise block
//! on its next write and never exit. Only the last [`RETAINED_BYTES`] are kept,
//! because a failing child writes its cause last.

use std::collections::VecDeque;
use std::fmt;
use std::io::{self, Read};
use std::process::ChildStderr;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::Duration;

/// The most standard-error bytes kept from one crash child: the final ones.
pub(crate) const RETAINED_BYTES: usize = 16_384;

/// How long collection waits for the reader after the child's group is dead.
///
/// Killing the group closes every write end its members held, so the reader
/// normally finishes at once. The bound only stops a descendant that left the
/// group from holding the harness open; that reader thread is then detached.
const RETIREMENT_GRACE: Duration = Duration::from_secs(5);

const READ_CHUNK_BYTES: usize = 4_096;

/// The retained end of a crash child's standard error.
pub(crate) struct ChildDiagnostic {
    retained: Vec<u8>,
    observed: u64,
}

impl ChildDiagnostic {
    /// Returns the final bytes the child wrote, at most [`RETAINED_BYTES`].
    #[cfg(test)]
    pub(crate) fn retained(&self) -> &[u8] {
        &self.retained
    }

    /// Returns how many bytes the child wrote in total.
    #[cfg(test)]
    pub(crate) const fn observed(&self) -> u64 {
        self.observed
    }

    /// Returns whether earlier output was discarded to respect the bound.
    pub(crate) fn truncated(&self) -> bool {
        u64::try_from(self.retained.len()).map_or(true, |retained| retained < self.observed)
    }
}

impl fmt::Display for ChildDiagnostic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = String::from_utf8_lossy(&self.retained);
        let text = text.trim_end();
        if self.observed == 0 {
            formatter.write_str("its standard error was empty")
        } else if self.truncated() {
            write!(
                formatter,
                "its standard error was truncated to the last {} of {} bytes: {text}",
                self.retained.len(),
                self.observed
            )
        } else {
            write!(formatter, "its standard error was: {text}")
        }
    }
}

/// A running reader of one child's standard error.
pub(super) struct StderrCapture {
    receiver: Receiver<Result<ChildDiagnostic, io::Error>>,
}

impl StderrCapture {
    /// Starts reading `stderr` on a new thread until the pipe closes.
    ///
    /// # Errors
    ///
    /// Returns the operating system's refusal to start the thread.
    pub(super) fn start(stderr: ChildStderr) -> Result<Self, io::Error> {
        let (sender, receiver) = mpsc::sync_channel(1);
        thread::Builder::new()
            .name("xtask-crash-child-stderr".into())
            .spawn(move || drop(sender.send(retain_tail(stderr, RETAINED_BYTES))))?;
        Ok(Self { receiver })
    }

    /// Returns the diagnostic once the pipe has closed.
    ///
    /// Call this only after the child's process group is dead. The wait is
    /// bounded by [`RETIREMENT_GRACE`].
    ///
    /// # Errors
    ///
    /// Returns the reader's I/O error, `TimedOut` when the pipe stays open
    /// past the grace period, or an error when the reader stopped unreported.
    pub(super) fn collect(self) -> Result<ChildDiagnostic, io::Error> {
        match self.receiver.recv_timeout(RETIREMENT_GRACE) {
            Ok(result) => result,
            Err(RecvTimeoutError::Timeout) => Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "crash-child standard error stayed open after its process group was killed",
            )),
            Err(RecvTimeoutError::Disconnected) => Err(io::Error::other(
                "crash-child standard-error reader stopped without a result",
            )),
        }
    }
}

/// Reads `reader` to its end, keeping at most `maximum` final bytes.
///
/// Memory stays within `maximum` plus one read chunk however much is written.
fn retain_tail(mut reader: impl Read, maximum: usize) -> Result<ChildDiagnostic, io::Error> {
    let mut buffer = [0_u8; READ_CHUNK_BYTES];
    let mut tail = VecDeque::with_capacity(maximum);
    let mut observed = 0_u64;
    loop {
        let read = match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => read,
            Err(source) if source.kind() == io::ErrorKind::Interrupted => continue,
            Err(source) => return Err(source),
        };
        let chunk = buffer
            .get(..read)
            .ok_or_else(|| io::Error::other("reader reported more bytes than its buffer"))?;
        observed = u64::try_from(read)
            .ok()
            .and_then(|read| observed.checked_add(read))
            .ok_or_else(|| io::Error::other("crash-child standard-error length overflowed"))?;
        tail.extend(chunk);
        let excess = tail.len().saturating_sub(maximum);
        tail.drain(..excess);
    }
    Ok(ChildDiagnostic {
        retained: tail.into(),
        observed,
    })
}
