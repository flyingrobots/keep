//! This module owns child execution that this process may not cut short.

use std::io::{self, Read as _};
use std::os::unix::process::CommandExt as _;
use std::process::{Child, ChildStderr, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::io::Errno;

use super::capture::wait_for_child;
use super::cleanup::cleanup_process;
use super::group_status::observe_end;
use super::{InterruptGuard, ProcessDeadline, ProcessError, ProcessOutput};

const STDERR_BYTES: usize = 65_536;
/// How long the error stream is still read after the child has succeeded, when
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
/// beyond 64 KiB is read and dropped.
///
/// A process that still holds that stream when the child has exited with code 0 is
/// waited for one second, not for its own end. After any other end, or when
/// observing the child failed, the stream is read to its end instead. A killed
/// `sudo` does not show that its tool has ended, and on a terminal it runs as two
/// processes: when the second one is killed, the first exits with code 1. The
/// stream closes when the tool ends. A tool that had closed it itself is not seen.
///
/// A caller that has cleanup to do holds the first signal with a
/// [`TerminationDeferral`](super::TerminationDeferral); otherwise it takes its
/// default action.
pub(crate) fn run_to_end(
    program: &'static str,
    command: &mut Command,
) -> Result<ProcessOutput, ProcessError> {
    let mut child = spawn(program, command)?;
    let mut stderr = Vec::new();
    let (read, status) = collect(&mut child, |child, stream| {
        read_while_running(program, child, stream, &mut stderr, || Ok(()))
    });
    let status = status.map_err(failure(program, "reap"))?;
    read?;
    Ok(output(status, stderr))
}

/// Runs a child that may be given up, and stops waiting for it after `limit`.
///
/// The stream is treated as in [`run_to_end`]. At the deadline or the first
/// signal the child's group is killed, and the child is reaped for at most two
/// seconds. A child of another user may survive both.
pub(crate) fn run_until(
    program: &'static str,
    command: &mut Command,
    limit: Duration,
) -> Result<ProcessOutput, ProcessError> {
    let deadline = ProcessDeadline::new(program, Some(limit))?;
    let interrupts = InterruptGuard::begin(program)?;
    let mut child = spawn(program, command)?;
    let mut stderr = Vec::new();
    let read = child.stderr.take().map_or(Ok(()), |mut stream| {
        read_while_running(program, &child, &mut stream, &mut stderr, || {
            interrupts.refusal(program).map_or(Ok(()), Err)?;
            deadline.remaining(program).map(drop)
        })
    });
    if let Err(error) = read {
        return Err(cleanup_process(&mut child, error));
    }
    let status = wait_for_child(program, &mut child, &deadline, &interrupts)?;
    Ok(output(status, stderr))
}

fn failure(program: &'static str, action: &'static str) -> impl FnOnce(io::Error) -> ProcessError {
    move |source| ProcessError::Io {
        program,
        action,
        source,
    }
}

fn spawn(program: &'static str, command: &mut Command) -> Result<Child, ProcessError> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .process_group(0)
        .spawn()
        .map_err(failure(program, "spawn"))
}

fn output(status: ExitStatus, stderr: Vec<u8>) -> ProcessOutput {
    ProcessOutput {
        code: status.code(),
        succeeded: status.success(),
        stdout: Vec::new(),
        stderr,
    }
}

/// Reads the error stream with `read`, then waits for the child's end.
///
/// When `read` fails, the stream is still read to its end: closing it could kill
/// the child at its next message, and leaving it full could block the child. A
/// process that holds the stream then extends the wait.
fn collect<E>(
    child: &mut Child,
    read: impl FnOnce(&Child, &mut ChildStderr) -> Result<(), E>,
) -> (Result<(), E>, io::Result<ExitStatus>) {
    let outcome = child.stderr.take().map_or(Ok(()), |mut stream| {
        let observed = read(child, &mut stream);
        if observed.is_err() {
            let _ = io::copy(&mut stream, &mut io::sink());
        }
        observed
    });
    (outcome, child.wait())
}

/// Reads until the stream ends, until the grace after the child's success, or
/// until `admit` refuses to go on.
fn read_while_running(
    program: &'static str,
    child: &Child,
    stream: &mut ChildStderr,
    kept: &mut Vec<u8>,
    mut admit: impl FnMut() -> Result<(), ProcessError>,
) -> Result<(), ProcessError> {
    let mut chunk = [0_u8; 4_096];
    let mut succeeded_at = None;
    loop {
        admit()?;
        if is_readable(stream).map_err(failure(program, "poll the standard error of"))? {
            let count = match stream.read(&mut chunk) {
                Err(source) if source.kind() == io::ErrorKind::Interrupted => continue,
                result => result.map_err(failure(program, "read the standard error of"))?,
            };
            if count == 0 {
                return Ok(());
            }
            let room = STDERR_BYTES.saturating_sub(kept.len());
            kept.extend(chunk.iter().take(count.min(room)));
        }
        match succeeded_at {
            None if has_succeeded(child).map_err(failure(program, "poll"))? => {
                succeeded_at = Some(Instant::now());
            }
            Some(at) if Instant::now().duration_since(at) >= HELD_STREAM_GRACE => return Ok(()),
            None | Some(_) => {}
        }
    }
}

/// Whether the child has exited with code 0.
fn has_succeeded(child: &Child) -> io::Result<bool> {
    Ok(observe_end(child)?.is_some_and(|end| end.exit_status() == Some(0)))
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
    fn a_descendant_that_holds_the_error_stream_does_not_extend_the_wait_after_success()
    -> Result<(), ProcessError> {
        let mut command = Command::new("sh");
        command.args(["-c", "sleep 30 & echo told >&2; exit 0"]);
        let started = Instant::now();
        let output = run_to_end("holder fixture", &mut command)?;

        assert!(
            started.elapsed() < Duration::from_secs(15),
            "waited {:?} for the holder",
            started.elapsed()
        );
        assert_eq!(output.code, Some(0));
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
        let (read, status) = collect(&mut child, |_, _| Err(io::Error::from(Errno::NOMEM)));

        assert_eq!(
            read.err().and_then(|source| source.raw_os_error()),
            Some(Errno::NOMEM.raw_os_error())
        );
        assert_eq!(status?.code(), Some(7));
        Ok(())
    }

    /// As `sudo` does when it is killed while its tool still runs.
    #[test]
    fn a_killed_child_does_not_end_the_wait_for_the_stream_its_tool_holds()
    -> Result<(), ProcessError> {
        let mut command = Command::new("sh");
        command.args(["-c", "{ sleep 3; echo late >&2; } & kill -KILL $$"]);
        let output = run_to_end("killed fixture", &mut command)?;

        assert_eq!(output.code, None);
        assert_eq!(output.stderr, b"late\n");
        Ok(())
    }

    /// As `sudo` does on a terminal when only its monitor is killed.
    #[test]
    fn a_failed_child_does_not_end_the_wait_for_the_stream_its_tool_holds()
    -> Result<(), ProcessError> {
        let mut command = Command::new("sh");
        command.args(["-c", "{ sleep 3; echo late >&2; } & exit 1"]);
        let output = run_to_end("failed fixture", &mut command)?;

        assert_eq!(output.code, Some(1));
        assert_eq!(output.stderr, b"late\n");
        Ok(())
    }

    #[test]
    fn a_check_does_not_wait_for_a_process_that_holds_its_error_stream() -> Result<(), ProcessError>
    {
        let mut command = Command::new("sh");
        command.args(["-c", "sleep 30 & exit 0"]);
        let output = run_until("check fixture", &mut command, Duration::from_secs(15))?;

        assert!(output.succeeded);
        Ok(())
    }

    #[test]
    fn a_check_that_is_given_up_reports_its_deadline_alone() {
        let mut command = Command::new("sleep");
        command.arg("30");
        let limit = Duration::from_millis(200);
        let outcome = run_until("check fixture", &mut command, limit);

        assert!(
            matches!(
                outcome,
                Err(ProcessError::Timeout { program: "check fixture", duration }) if duration == limit
            ),
            "{:?}",
            outcome.err()
        );
    }
}
