//! This module owns deadline-bounded crash-child execution and termination.

use std::fs;
use std::os::unix::net::UnixListener;
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};

use crate::bounded_process::ProcessGroup;
use crate::test_directory::TestDirectory;

use super::DurabilityCrashMatrixError;
use super::child::marker;
use super::child_diagnostic::StderrCapture;
use super::child_exit::ChildExit;
use super::readiness;
use super::restart;
use xtask::DurabilityCrashCase;

pub(super) fn run(
    repository_root: &Path,
    case: DurabilityCrashCase,
) -> Result<(), DurabilityCrashMatrixError> {
    run_observed(repository_root, case, None)
}

pub(super) fn run_observed(
    repository_root: &Path,
    case: DurabilityCrashCase,
    mut evidence: Option<&mut super::evidence::Attempt<'_>>,
) -> Result<(), DurabilityCrashMatrixError> {
    let directory = TestDirectory::create("durability-crash")
        .map_err(|source| DurabilityCrashMatrixError::io("create crash-case directory", source))?;
    let socket_path = directory.path().join("ready.sock");
    let listener = listener(&socket_path)?;
    let command = child_command(repository_root, directory.path(), &socket_path, case)?;
    let end = await_readiness(&listener, command, Some(case), evidence.as_deref_mut());
    if evidence.is_none() && end.is_err() {
        return end;
    }
    let marker = verify_marker(directory.path(), case, evidence.as_deref_mut());
    end?;
    marker?;
    let store = directory.path().join("store");
    if let Some(attempt) = evidence {
        attempt.observe(&store, case)?;
    } else {
        restart::verify(&store, case)?;
    }
    drop(listener);
    fs::remove_file(&socket_path)
        .map_err(|source| DurabilityCrashMatrixError::io("remove readiness socket", source))?;
    directory
        .close()
        .map_err(|source| DurabilityCrashMatrixError::io("remove crash-case directory", source))
}

pub(super) fn listener(path: &Path) -> Result<UnixListener, DurabilityCrashMatrixError> {
    let listener = UnixListener::bind(path)
        .map_err(|source| DurabilityCrashMatrixError::io("bind readiness socket", source))?;
    listener
        .set_nonblocking(true)
        .map_err(|source| DurabilityCrashMatrixError::io("configure readiness socket", source))?;
    Ok(listener)
}

fn child_command(
    repository_root: &Path,
    case_root: &Path,
    socket_path: &Path,
    case: DurabilityCrashCase,
) -> Result<Command, DurabilityCrashMatrixError> {
    let executable = std::env::current_exe()
        .map_err(|source| DurabilityCrashMatrixError::io("resolve xtask executable", source))?;
    let mut command = Command::new(executable);
    command
        .current_dir(repository_root)
        .arg("__durability-crash-child")
        .arg(case.point().identifier())
        .arg(case.position().identifier());
    if let Some(occurrence) = case.occurrence() {
        command.arg(occurrence.get().to_string());
    }
    command.arg(case_root).arg(socket_path);
    Ok(command)
}

/// Runs one crash child until it signals readiness, then kills its process group.
///
/// The readiness stream stays open until the group is terminated, so the
/// child cannot observe the parent's departure before it dies. The whole wait
/// is bounded by [`readiness::DEADLINE`]. The child's standard error is read
/// from spawn onward. When readiness fails, the child may exit by itself until
/// the deadline, and the refusal carries the readiness error, the child's exit
/// status or signal, and the bounded tail of that stream. A child that becomes
/// ready and is killed reports nothing.
///
/// Collection waits at most the capture's grace period for the pipe to close.
/// A process outside the group that still holds the child's standard error
/// therefore fails even a ready run, rather than leaving its output unread.
fn await_readiness(
    listener: &UnixListener,
    mut command: Command,
    case: Option<DurabilityCrashCase>,
    mut evidence: Option<&mut super::evidence::Attempt<'_>>,
) -> Result<(), DurabilityCrashMatrixError> {
    let deadline = readiness::deadline()?;
    command.stderr(Stdio::piped());
    let (mut child, group) = spawn(command)?;
    let capture = start_capture(group, &mut child)?;
    let readiness =
        readiness::wait_for_ready(listener, &mut child, deadline).and_then(|mut stream| {
            if let Some(target) =
                case.filter(|c| c.point().sequence() == xtask::DurabilityCrashSequence::Retention)
            {
                readiness::confirm(&mut stream, target, deadline, evidence.as_deref_mut())?;
            }
            Ok(stream)
        });
    if readiness.is_err() {
        readiness::await_exit(&mut child, deadline);
    }
    let status = terminate(group, &mut child);
    // Every member of the group is dead, so the pipe's write ends are closed.
    let diagnostic = capture
        .collect()
        .map_err(|source| Box::new(collection_failure(source)));
    if let Some(attempt) = evidence {
        attempt.supervise(
            readiness.as_ref().ok().map(|_| "r"),
            status.as_ref().ok(),
            diagnostic.as_ref().ok(),
        )?;
    }
    match readiness {
        Ok(_readiness_stream) => {
            let exit = status?;
            admit_killed(exit)?;
            diagnostic.map(drop).map_err(|source| *source)
        }
        Err(readiness) => Err(DurabilityCrashMatrixError::ChildNotReady {
            readiness: Box::new(readiness),
            exit: ChildExit::from_wait(status),
            diagnostic,
        }),
    }
}

/// Wraps a standard-error collection failure, keeping it as the error source.
const fn collection_failure(source: std::io::Error) -> DurabilityCrashMatrixError {
    DurabilityCrashMatrixError::io("collect crash-child standard error", source)
}

/// Starts the standard-error capture, or terminates and reaps the child.
///
/// A refusal keeps the capture error as its source and the child's observed
/// exit, or the termination failure inside [`ChildExit::Unobserved`].
fn start_capture(
    group: ProcessGroup,
    child: &mut Child,
) -> Result<StderrCapture, DurabilityCrashMatrixError> {
    let started = child
        .stderr
        .take()
        .ok_or_else(|| std::io::Error::other("crash-child standard error was not piped"))
        .and_then(StderrCapture::start);
    started.map_err(
        |source| DurabilityCrashMatrixError::StderrCaptureNotStarted {
            source,
            exit: ChildExit::from_wait(terminate(group, child)),
        },
    )
}

/// Spawns the child, then drops the command.
///
/// A `Command` keeps the parent's copy of every descriptor it was given for
/// the child's standard streams. Dropping it here leaves the child as the only
/// holder, so the child's death closes them.
fn spawn(mut command: Command) -> Result<(Child, ProcessGroup), DurabilityCrashMatrixError> {
    let spawned = crate::bounded_process::spawn_in_process_group(&mut command);
    drop(command);
    let mut child =
        spawned.map_err(|source| DurabilityCrashMatrixError::io("spawn crash child", source))?;
    match ProcessGroup::for_child(&child) {
        Ok(group) => Ok((child, group)),
        Err(source) => {
            let admission =
                DurabilityCrashMatrixError::io("admit crash-child process group", source);
            child
                .kill()
                .map_err(|source| DurabilityCrashMatrixError::io("kill crash child", source))?;
            child
                .wait()
                .map_err(|source| DurabilityCrashMatrixError::io("reap crash child", source))?;
            Err(admission)
        }
    }
}

/// Kills the child's process group and reaps the child, returning its status.
fn terminate(
    group: ProcessGroup,
    child: &mut Child,
) -> Result<ExitStatus, DurabilityCrashMatrixError> {
    if let Err(group_error) = group.terminate() {
        child
            .kill()
            .map_err(|source| DurabilityCrashMatrixError::io("kill crash child", source))?;
        child
            .wait()
            .map_err(|source| DurabilityCrashMatrixError::io("reap crash child", source))?;
        return Err(DurabilityCrashMatrixError::io(
            "terminate crash-child process group",
            group_error,
        ));
    }
    child
        .wait()
        .map_err(|source| DurabilityCrashMatrixError::io("reap crash child", source))
}

/// Requires a ready child to have died by the parent's signal.
fn admit_killed(status: ExitStatus) -> Result<(), DurabilityCrashMatrixError> {
    if status.signal().is_some() {
        Ok(())
    } else {
        Err(DurabilityCrashMatrixError::ChildSurvivedTermination {
            code: status.code(),
        })
    }
}

pub(super) fn verify_marker(
    case_root: &Path,
    case: DurabilityCrashCase,
    evidence: Option<&mut super::evidence::Attempt<'_>>,
) -> Result<(), DurabilityCrashMatrixError> {
    let observed = fs::read(case_root.join("prepared-case"))
        .map_err(|source| DurabilityCrashMatrixError::io("read crash-case marker", source))?;
    if let Some(attempt) = evidence {
        attempt.boundary(&observed)?;
    }
    if observed == marker(case) {
        Ok(())
    } else {
        Err(DurabilityCrashMatrixError::artifact_bytes(
            "prepared-case",
            &marker(case),
            &observed,
        ))
    }
}

#[cfg(test)]
#[path = "process/tests.rs"]
mod tests;
