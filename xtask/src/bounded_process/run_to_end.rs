//! This module owns child execution that this process may not cut short.

use std::io::{self, Read as _};
use std::os::unix::process::CommandExt as _;
use std::process::{Command, Stdio};

use super::{ProcessError, ProcessOutput};

const STDERR_BYTES: u64 = 65_536;

/// Runs a child to its own end and keeps the start of its standard error.
///
/// For a child of another user, which this process may not kill: a deadline or
/// a signal could only stop waiting for it. No failure after the spawn returns
/// before the child has ended. Input and output are closed, and standard error
/// beyond 64 KiB is read and dropped. A caller that has cleanup to do holds the
/// first signal with a [`TerminationDeferral`](super::TerminationDeferral);
/// otherwise it takes its default action.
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
    let read = child.stderr.take().map_or(Ok(0), |mut stream| {
        stream
            .by_ref()
            .take(STDERR_BYTES)
            .read_to_end(&mut stderr)?;
        io::copy(&mut stream, &mut io::sink())
    });
    let status = child.wait().map_err(failure("reap"))?;
    read.map_err(failure("read the standard error of"))?;
    Ok(ProcessOutput {
        code: status.code(),
        succeeded: status.success(),
        stdout: Vec::new(),
        stderr,
    })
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
}
