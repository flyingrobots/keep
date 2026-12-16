//! This module owns the two external sources a release reads: Git, for the
//! first-parent merges of the range, and the GitHub CLI, for each merged pull
//! request's description. Both run deadline-bounded with bounded output.

use std::env;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::bounded_process::{self, CaptureLimits};

use super::changelog_error::ChangelogError;
use super::first_parent::{self, FirstParentMerge};
use super::gh_pull_request::{self, GH_FIELDS};
use super::release_identity::CommitId;
use super::release_inputs::{ReleaseChange, ReleaseRange};

const PROCESS_DEADLINE: Duration = Duration::from_mins(2);
const CAPTURE_LIMITS: CaptureLimits = CaptureLimits::new(16_777_216, 65_536);

/// Resolves a revision the release author named to a full commit.
///
/// # Errors
///
/// Refuses an option-like revision and one Git cannot resolve to a commit.
pub(super) fn resolve(root: &Path, revision: &str) -> Result<CommitId, ChangelogError> {
    if revision.starts_with('-') || revision.is_empty() {
        return Err(ChangelogError::InvalidValue {
            field: "revision",
            observed: revision.to_owned(),
        });
    }
    let object = format!("{revision}^{{commit}}");
    let output = git(root, &["rev-parse", "--verify", "--quiet", &object])?;
    CommitId::parse(output.trim_end_matches('\n')).ok_or(ChangelogError::InvalidValue {
        field: "git rev-parse output",
        observed: output,
    })
}

/// Lists the pull requests merged on the first-parent line `from..to`.
///
/// # Errors
///
/// Returns Git failures and every refusal of [`first_parent::merges`].
pub(super) fn merges(
    root: &Path,
    range: &ReleaseRange,
) -> Result<Vec<FirstParentMerge>, ChangelogError> {
    let span = format!("{}..{}", range.from, range.to);
    let listing = git(
        root,
        &["log", "--first-parent", "--format=%H%x09%s", &span, "--"],
    )?;
    first_parent::merges(&listing)
}

/// Reads one merged pull request's description through `gh`.
///
/// # Errors
///
/// Returns `gh` failures and every refusal of [`gh_pull_request::admit`].
pub(super) fn change(
    root: &Path,
    merge: &FirstParentMerge,
) -> Result<ReleaseChange, ChangelogError> {
    let number = merge.number.to_string();
    let mut command = Command::new("gh");
    command
        .args(["pr", "view", &number, "--json", GH_FIELDS])
        .current_dir(root)
        .stdin(Stdio::null());
    let answer = run("gh", &mut command)?;
    gh_pull_request::admit(merge, &answer)
}

fn git(root: &Path, arguments: &[&str]) -> Result<String, ChangelogError> {
    let path = env::var_os("PATH").unwrap_or_default();
    let mut command = Command::new("git");
    command
        .args(arguments)
        .current_dir(root)
        .stdin(Stdio::null())
        .env_clear()
        .env("PATH", path)
        .env("LC_ALL", "C")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_OPTIONAL_LOCKS", "0");
    run("git", &mut command)
}

fn run(program: &'static str, command: &mut Command) -> Result<String, ChangelogError> {
    let output = bounded_process::capture_with_limits(
        program,
        command,
        Some(PROCESS_DEADLINE),
        CAPTURE_LIMITS,
        Command::spawn,
    )
    .map_err(|source| ChangelogError::Process { program, source })?;
    if !output.succeeded {
        return Err(ChangelogError::ProcessFailed {
            program,
            code: output.code,
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        });
    }
    String::from_utf8(output.stdout).map_err(|_| ChangelogError::ProcessFailed {
        program,
        code: output.code,
        stderr: String::from("standard output is not UTF-8"),
    })
}
