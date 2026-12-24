//! This module owns child execution that this process may not cut short.

use std::io::{self, Read as _};
use std::os::unix::process::CommandExt as _;
use std::process::{Child, ChildStderr, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::io::Errno;

use super::group_status::has_exited;
use super::{ProcessError, ProcessOutput};

const STDERR_BYTES: usize = 65_536;
/// How long the error stream is still read after the child has ended, when
/// another process keeps it open.
const HELD_STREAM_GRACE: Duration = Duration::from_secs(1);
const POLL_INTERVAL: Timespec = Timespec {
    tv_sec: 0,
    tv_nsec: 10_000_000,
};

/// Runs a child to its own end and keeps the start of its standard error.
///
/// For a child of another user, which this process may not kill: a deadline or
/// a signal could only stop waiting for it. No failure after the spawn returns
/// before the child has ended. Input and output are closed, and standard error
/// beyond 64 KiB is read and dropped. A process that still holds that stream
/// when the child has ended is waited for one second, not for its own end, unless
/// observing the child failed. A caller that has cleanup to do holds the first
/// signal with a [`TerminationDeferral`](super::TerminationDeferral); otherwise
/// it takes its default action.
pub(crate) fn run_to_end(
    program: &'static str,
    command: &mut Command,
) -> Result<ProcessOutput, ProcessError> {
    let failure = |action| {
        move |source| ProcessError::Io {
            program,
            action,
            source,
        }
    };
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .process_group(0)
        .spawn()
        .map_err(failure("spawn"))?;
    let mut stderr = Vec::new();
    let (read, status) = collect(&mut child, |child, stream| {
        read_while_running(child, stream, &mut stderr)
    });
    let status = status.map_err(failure("reap"))?;
    read.map_err(failure("read the standard error of"))?;
    Ok(ProcessOutput {
        code: status.code(),
        succeeded: status.success(),
        stdout: Vec::new(),
        stderr,
    })
}

/// Reads the error stream with `read`, then waits for the child's end.
///
/// When `read` fails, the stream is still read to its end: closing it could kill
/// the child at its next message, and leaving it full could block the child. Only
/// then does a process that holds the stream extend the wait.
fn collect(
    child: &mut Child,
    read: impl FnOnce(&Child, &mut ChildStderr) -> io::Result<()>,
) -> (io::Result<()>, io::Result<ExitStatus>) {
    let outcome = child.stderr.take().map_or(Ok(()), |mut stream| {
        let observed = read(child, &mut stream);
        if observed.is_err() {
            let _ = io::copy(&mut stream, &mut io::sink());
        }
        observed
    });
    (outcome, child.wait())
}

/// Reads until the stream ends, or until the grace after the child's end.
fn read_while_running(
    child: &Child,
    stream: &mut ChildStderr,
    kept: &mut Vec<u8>,
) -> io::Result<()> {
    let mut chunk = [0_u8; 4_096];
    let mut ended = None;
    loop {
        if is_readable(stream)? {
            let count = match stream.read(&mut chunk) {
                Err(source) if source.kind() == io::ErrorKind::Interrupted => continue,
                result => result?,
            };
            if count == 0 {
                return Ok(());
            }
            let room = STDERR_BYTES.saturating_sub(kept.len());
            kept.extend(chunk.iter().take(count.min(room)));
        }
        match ended {
            None if has_exited(child)? => ended = Some(Instant::now()),
            Some(at) if Instant::now().duration_since(at) >= HELD_STREAM_GRACE => return Ok(()),
            None | Some(_) => {}
        }
    }
}

/// Waits a moment for data or the end of the stream.
fn is_readable(stream: &ChildStderr) -> io::Result<bool> {
    match poll(
        &mut [PollFd::new(stream, PollFlags::IN)],
        Some(&POLL_INTERVAL),
    ) {
        Ok(ready) => Ok(ready > 0),
        Err(Errno::INTR) => Ok(false),
        Err(source) => Err(source.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_child_with_more_diagnostics_than_are_kept_still_reaches_its_end()
    -> Result<(), ProcessError> {
        let mut command = Command::new("sh");
        command.args(["-c", "head -c 300000 /dev/zero >&2; exit 7"]);
        let output = run_to_end("diagnostic fixture", &mut command)?;

        assert_eq!(output.code, Some(7));
        assert!(!output.succeeded);
        assert_eq!(output.stderr.len(), 65_536);
        Ok(())
    }

    #[test]
    fn a_descendant_that_holds_the_error_stream_does_not_extend_the_wait()
    -> Result<(), ProcessError> {
        let mut command = Command::new("sh");
        command.args(["-c", "sleep 30 & echo told >&2; exit 3"]);
        let started = Instant::now();
        let output = run_to_end("holder fixture", &mut command)?;

        assert!(
            started.elapsed() < Duration::from_secs(15),
            "waited {:?} for the holder",
            started.elapsed()
        );
        assert_eq!(output.code, Some(3));
        assert_eq!(output.stderr, b"told\n");
        Ok(())
    }

    #[test]
    fn a_child_that_closed_its_error_stream_is_still_waited_for() -> Result<(), ProcessError> {
        let mut command = Command::new("sh");
        command.args(["-c", "exec 2>&-; sleep 2; exit 4"]);
        let started = Instant::now();
        let output = run_to_end("silent fixture", &mut command)?;

        assert!(started.elapsed() >= Duration::from_secs(2));
        assert_eq!(output.code, Some(4));
        Ok(())
    }

    /// `head` reports the broken pipe that a closed stream would give it.
    #[test]
    fn a_failure_to_observe_the_child_does_not_break_its_error_stream() -> io::Result<()> {
        let mut child = Command::new("sh")
            .args([
                "-c",
                "sleep 1; head -c 300000 /dev/zero >&2 || exit 9; exit 7",
            ])
            .stderr(Stdio::piped())
            .spawn()?;
        let (read, status) = collect(&mut child, |_, _| Err(Errno::NOMEM.into()));

        assert_eq!(
            read.err().and_then(|source| source.raw_os_error()),
            Some(Errno::NOMEM.raw_os_error())
        );
        assert_eq!(status?.code(), Some(7));
        Ok(())
    }
}
