//! This module owns child execution that ends the child's whole group.

use std::io;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command};
use std::thread;
use std::time::Duration;

use rustix::process::{Pid, WaitId, WaitIdOptions, WaitIdStatus, waitid};

use super::cleanup::cleanup_process;
use super::{InterruptGuard, ProcessError, ProcessGroup, ProcessOutput};

const POLL_INTERVAL: Duration = Duration::from_millis(10);

/// Runs a child without a deadline, then kills what is left of its group.
///
/// Output streams are inherited. The group is killed when the child has exited
/// and before it is reaped: until then its identifier cannot name another
/// group. A descendant that moved itself to another group or session is not
/// reached. Killed processes may still be exiting when this returns.
pub(crate) fn status_ending_group(
    program: &'static str,
    command: &mut Command,
) -> Result<ProcessOutput, ProcessError> {
    let interrupts = InterruptGuard::begin(program)?;
    command.process_group(0);
    let failure = |action| {
        move |source| ProcessError::Io {
            program,
            action,
            source,
        }
    };
    let mut child = command.spawn().map_err(failure("spawn"))?;
    loop {
        if let Some(error) = interrupts.refusal(program) {
            return Err(cleanup_process(&mut child, error));
        }
        match observe_end(&child) {
            Err(source) => return Err(cleanup_process(&mut child, failure("poll")(source))),
            Ok(Some(_)) => break,
            Ok(None) => thread::sleep(POLL_INTERVAL),
        }
    }
    let ended = ProcessGroup::for_child(&child).and_then(ProcessGroup::terminate);
    let status = child.wait().map_err(failure("reap"))?;
    ended.map_err(failure("end the group of"))?;
    Ok(ProcessOutput {
        code: status.code(),
        succeeded: status.success(),
        stdout: Vec::new(),
        stderr: Vec::new(),
    })
}

/// How the child has ended, or `None` while it runs. It is left to be reaped.
pub(super) fn observe_end(child: &Child) -> io::Result<Option<WaitIdStatus>> {
    let options = WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT;
    Ok(waitid(WaitId::Pid(Pid::from_child(child)), options)?)
}

#[cfg(test)]
mod tests {
    use std::io::Read as _;

    use super::*;

    #[test]
    fn a_descendant_in_the_group_does_not_outlive_the_child() -> Result<(), io::Error> {
        let (mut reader, writer) = io::pipe()?;
        let mut command = Command::new("sh");
        command
            .args(["-c", "{ sleep 5; echo survived; } & exit 3"])
            .stdout(writer);
        let output = status_ending_group("group fixture", &mut command);
        // The command holds this process's copy of the pipe's write end.
        drop(command);
        let mut written = String::new();
        // Ends only when no descendant holds the write end any more.
        reader.read_to_string(&mut written)?;

        assert!(
            matches!(&output, Ok(output) if output.code == Some(3)),
            "{:?}",
            output.err()
        );
        assert_eq!(written, "");
        Ok(())
    }
}
