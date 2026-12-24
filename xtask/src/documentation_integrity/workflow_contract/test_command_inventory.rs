//! This module owns the CI test-command inventory: every `cargo` command the
//! workflow ran before the jobs were split for #460, the build profile it
//! runs in and the runner and filesystem it runs on. A second table lists the
//! commands that joined the reviewed coverage since.
//!
//! The contract refuses a workflow in which a reviewed command does not run
//! exactly once on its filesystem, runs under a step or job condition, or runs
//! in a job whose execution an unreviewed job key can skip, multiply or
//! redirect. It does not refuse new commands: a later lane adds rows here when
//! it becomes part of the reviewed coverage.

mod reviewed_commands;

use yaml_rust2::{Yaml, YamlLoader};

use super::super::error::DocumentationError;
use super::{CI_PATH, mapping_has_exact_fields};
use reviewed_commands::{ADDED_COMMANDS, Filesystem, REVIEWED_COMMANDS, ReviewedCommand};

/// The step that moves the macOS scratch directory off the refused `/var` link.
const MACOS_SCRATCH_SELECTION: &str = r#"echo "TMPDIR=$RUNNER_TEMP/" >> "$GITHUB_ENV""#;
/// The step that points the scratch-root tests at default APFS.
const DEFAULT_APFS_SELECTION: &str = concat!(
    "mkdir \"$RUNNER_TEMP/keep-default\"\n",
    "echo \"KEEP_TEST_SCRATCH_ROOT=$RUNNER_TEMP/keep-default\" >> \"$GITHUB_ENV\"\n",
    "echo \"KEEP_TEST_EXPECT_APFS_VARIANT=default\" >> \"$GITHUB_ENV\"",
);
/// The step that creates and mounts the case-sensitive APFS image.
const CASE_SENSITIVE_APFS_MOUNT: &str = concat!(
    "hdiutil create -size 1g -type SPARSE -fs \"Case-sensitive APFS\" -volname keep-cs ",
    "\"$RUNNER_TEMP/keep-cs.sparseimage\"\n",
    "mkdir \"$RUNNER_TEMP/keep-cs\"\n",
    "hdiutil attach -nobrowse -mountpoint \"$RUNNER_TEMP/keep-cs\" ",
    "\"$RUNNER_TEMP/keep-cs.sparseimage\"",
);
/// A command that names the case-sensitive mount runs its scratch state there.
const CASE_SENSITIVE_MOUNT_REFERENCE: &str = "$RUNNER_TEMP/keep-cs";
/// Job keys that leave a job's steps running unconditionally, once, on the
/// selected runner with the default shell and environment.
const REVIEWED_JOB_KEYS: &[&str] = &["name", "runs-on", "timeout-minutes", "steps"];

/// One `cargo` run step observed in the workflow, with where it runs.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) struct ObservedCommand<'a> {
    /// The job identifier under `jobs`.
    pub(super) job: &'a str,
    /// The run body without trailing newlines.
    pub(super) command: &'a str,
    /// The filesystem the preceding steps of the job selected for it.
    pub(super) filesystem: Filesystem,
}

/// Admits the workflow when every reviewed command runs exactly once on its
/// filesystem, in an unconditional step of an unconditional job.
pub(super) fn admit(workflow: &str) -> Result<(), DocumentationError> {
    admit_commands(workflow, REVIEWED_COMMANDS)?;
    admit_commands(workflow, ADDED_COMMANDS)
}

/// Admits the workflow for the rows of one reviewed table.
fn admit_commands(workflow: &str, commands: &[ReviewedCommand]) -> Result<(), DocumentationError> {
    let document = parse(workflow)?;
    let observed = observe(&document)?;
    for reviewed in commands {
        let mut matches = observed.iter().filter(|seen| {
            seen.command == reviewed.command && seen.filesystem == reviewed.filesystem
        });
        let Some(seen) = matches.next() else {
            return Err(refuse(
                reviewed,
                "reviewed test command runs on its filesystem",
            ));
        };
        if matches.next().is_some() {
            return Err(refuse(reviewed, "reviewed test command runs exactly once"));
        }
        admit_execution(&document["jobs"][seen.job], reviewed)?;
    }
    Ok(())
}

/// Lists every `cargo` run step of the workflow with the filesystem its job
/// selected for it, in document order.
pub(super) fn observe(document: &Yaml) -> Result<Vec<ObservedCommand<'_>>, DocumentationError> {
    let Some(jobs) = document["jobs"].as_hash() else {
        return Err(contract("workflow defines jobs"));
    };
    let mut observed = Vec::new();
    for (job, definition) in jobs {
        let Some(job) = job.as_str() else {
            return Err(contract("workflow job identifiers are strings"));
        };
        observed.extend(observe_job(job, definition));
    }
    Ok(observed)
}

fn observe_job<'a>(job: &'a str, definition: &'a Yaml) -> Vec<ObservedCommand<'a>> {
    let runner = definition["runs-on"].as_str();
    let mut selections = Selections::default();
    let mut observed = Vec::new();
    for step in definition["steps"].as_vec().map_or(&[][..], Vec::as_slice) {
        let Some(command) = step["run"].as_str().map(|run| run.trim_end_matches('\n')) else {
            continue;
        };
        // A selection counts only from a step that always runs as written.
        if mapping_has_exact_fields(step, &["name", "run"]) {
            selections.record(command);
        }
        if invokes_cargo(command) {
            let filesystem = selections.filesystem(runner, command);
            observed.push(ObservedCommand {
                job,
                command,
                filesystem,
            });
        }
    }
    observed
}

/// Whether any line of a run body starts a `cargo` command, possibly after
/// inline environment assignments.
fn invokes_cargo(command: &str) -> bool {
    command.lines().any(|line| {
        line.split_whitespace()
            .find(|word| !word.contains('='))
            .is_some_and(|word| word == "cargo")
    })
}

/// The filesystem selections made by the steps a job has run so far.
#[derive(Default)]
struct Selections {
    macos_scratch: bool,
    default_apfs: bool,
    case_sensitive_mount: bool,
}

impl Selections {
    fn record(&mut self, command: &str) {
        self.macos_scratch |= command == MACOS_SCRATCH_SELECTION;
        self.default_apfs |= command == DEFAULT_APFS_SELECTION;
        self.case_sensitive_mount |= command == CASE_SENSITIVE_APFS_MOUNT;
    }

    fn filesystem(&self, runner: Option<&str>, command: &str) -> Filesystem {
        match runner {
            Some("ubuntu-latest") => Filesystem::LinuxRunner,
            Some("macos-15") if !self.macos_scratch => Filesystem::Unreviewed,
            Some("macos-15") if command.contains(CASE_SENSITIVE_MOUNT_REFERENCE) => {
                if self.case_sensitive_mount {
                    Filesystem::CaseSensitiveApfs
                } else {
                    Filesystem::Unreviewed
                }
            }
            Some("macos-15") if self.default_apfs => Filesystem::DefaultApfs,
            Some("macos-15") => Filesystem::MacosRunner,
            _ => Filesystem::Unreviewed,
        }
    }
}

/// Refuses a reviewed command whose step or job can be skipped, tolerated,
/// multiplied or redirected.
fn admit_execution(job: &Yaml, reviewed: &ReviewedCommand) -> Result<(), DocumentationError> {
    if !mapping_has_exact_fields_within(job, REVIEWED_JOB_KEYS) {
        return Err(refuse(
            reviewed,
            "reviewed test command job keys are name, runs-on, timeout-minutes and steps",
        ));
    }
    let steps = job["steps"].as_vec().map_or(&[][..], Vec::as_slice);
    let unconditional = steps
        .iter()
        .filter(|step| {
            step["run"].as_str().map(|run| run.trim_end_matches('\n')) == Some(reviewed.command)
        })
        .all(|step| mapping_has_exact_fields(step, &["name", "run"]));
    if unconditional {
        Ok(())
    } else {
        Err(refuse(
            reviewed,
            "reviewed test command step fields are exactly name and run",
        ))
    }
}

/// Whether every key of `mapping` is in `fields`; absent keys are allowed.
fn mapping_has_exact_fields_within(mapping: &Yaml, fields: &[&str]) -> bool {
    mapping.as_hash().is_some_and(|mapping| {
        mapping
            .keys()
            .all(|field| field.as_str().is_some_and(|field| fields.contains(&field)))
    })
}

fn parse(workflow: &str) -> Result<Yaml, DocumentationError> {
    let documents = YamlLoader::load_from_str(workflow).map_err(|source| {
        DocumentationError::RepositoryYaml {
            path: CI_PATH,
            source,
        }
    })?;
    match <[Yaml; 1]>::try_from(documents) {
        Ok([document]) => Ok(document),
        Err(_) => Err(contract("workflow contains exactly one YAML document")),
    }
}

fn refuse(reviewed: &ReviewedCommand, requirement: &'static str) -> DocumentationError {
    DocumentationError::RepositoryContractAt {
        path: CI_PATH,
        subject: format!(
            "`{}` on {} in the {} profile",
            reviewed.command,
            reviewed.filesystem.label(),
            reviewed.profile.label()
        ),
        requirement,
    }
}

const fn contract(requirement: &'static str) -> DocumentationError {
    DocumentationError::RepositoryContract {
        path: CI_PATH,
        requirement,
    }
}

#[cfg(test)]
#[path = "test_command_inventory/tests.rs"]
mod tests;
