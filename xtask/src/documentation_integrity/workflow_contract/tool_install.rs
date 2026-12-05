//! This module owns the CI tool-install step contract.
//!
//! The `quality` and `dependency-policy` jobs install executables that the
//! repository does not build. Their admitted sources are recorded in
//! `docs/dependencies/ci-installed-tools.md`; this contract refuses a workflow
//! whose action pins or tool inputs differ from that record.

use yaml_rust2::{Yaml, YamlLoader};

use super::super::error::DocumentationError;
use super::{CHECKOUT_ACTION, CHECKOUT_ACTION_PREFIX, CI_PATH, mapping_has_exact_fields};

const INSTALL_ACTION: &str = "taiki-e/install-action@893d6ee8d714b6c7dfe2bcd94e5759e9a7958a7e";
const INSTALL_ACTION_PREFIX: &str = "taiki-e/install-action@";
/// Job fields that would redirect where or how an install step executes.
const OVERRIDING_JOB_FIELDS: &[&str] = &["env", "defaults", "container"];
/// A `run` body containing this word is treated as installing a tool.
const INSTALL_WORD: &str = "install";
const STRACE_INSTALL_COMMAND: &str =
    "sudo apt-get update\nsudo apt-get install --yes strace\nstrace --version";

/// The reviewed tool installs of one CI job.
struct ToolInstallJob {
    /// Job identifier under the workflow's `jobs` mapping.
    job: &'static str,
    /// Diagnostic location of the job.
    subject: &'static str,
    /// Diagnostic location of an action reference in the job.
    action_field: &'static str,
    /// Diagnostic location of the install action's tool list.
    tool_field: &'static str,
    /// The exact admitted `tool` input, versions included.
    tools: &'static str,
    /// The exact admitted `run` bodies that install tools.
    install_commands: &'static [&'static str],
}

const REVIEWED_JOBS: &[ToolInstallJob] = &[
    ToolInstallJob {
        job: "quality",
        subject: "jobs.quality",
        action_field: "jobs.quality.steps.uses",
        tool_field: "jobs.quality.steps.with.tool",
        tools: "b3sum@1.8.5",
        install_commands: &[STRACE_INSTALL_COMMAND],
    },
    ToolInstallJob {
        job: "dependency-policy",
        subject: "jobs.dependency-policy",
        action_field: "jobs.dependency-policy.steps.uses",
        tool_field: "jobs.dependency-policy.steps.with.tool",
        tools: "cargo-deny@0.18.9,cargo-audit@0.22.0",
        install_commands: &[],
    },
];

/// Admits the tool-install steps of the reviewed CI jobs.
pub(super) fn admit(workflow: &str) -> Result<(), DocumentationError> {
    let documents = YamlLoader::load_from_str(workflow).map_err(|source| {
        DocumentationError::RepositoryYaml {
            path: CI_PATH,
            source,
        }
    })?;
    let [document] = documents.as_slice() else {
        return Err(DocumentationError::RepositoryContract {
            path: CI_PATH,
            requirement: "workflow contains exactly one YAML document",
        });
    };
    REVIEWED_JOBS
        .iter()
        .try_for_each(|reviewed| admit_job(reviewed, &document["jobs"][reviewed.job]))
}

fn admit_job(reviewed: &ToolInstallJob, job: &Yaml) -> Result<(), DocumentationError> {
    let Some(steps) = job["steps"].as_vec() else {
        return Err(refuse(
            reviewed,
            "workflow defines the tool install job steps",
        ));
    };
    if OVERRIDING_JOB_FIELDS
        .iter()
        .any(|field| !job[*field].is_badvalue())
    {
        return Err(refuse(
            reviewed,
            "tool install job does not override step execution",
        ));
    }
    let mut installs = 0_usize;
    for step in steps {
        if step["uses"].is_badvalue() {
            admit_run(reviewed, step)?;
        } else if admit_action(reviewed, step)? == JobAction::ToolInstall {
            installs = installs.saturating_add(1);
        }
    }
    if installs == 1 {
        Ok(())
    } else {
        Err(refuse(reviewed, "tool install action runs exactly once"))
    }
}

fn admit_run(reviewed: &ToolInstallJob, step: &Yaml) -> Result<(), DocumentationError> {
    let Some(run) = step["run"].as_str() else {
        return Ok(());
    };
    let run = run.trim_end_matches('\n');
    if !run.contains(INSTALL_WORD) || reviewed.install_commands.contains(&run) {
        Ok(())
    } else {
        Err(refuse(
            reviewed,
            "run commands that install tools are reviewed",
        ))
    }
}

fn admit_action(reviewed: &ToolInstallJob, step: &Yaml) -> Result<JobAction, DocumentationError> {
    let action = step["uses"].as_str();
    if action.is_some_and(|action| action.starts_with(CHECKOUT_ACTION_PREFIX)) {
        require_pin(reviewed, CHECKOUT_ACTION, action)?;
        return Ok(JobAction::Checkout);
    }
    if !action.is_some_and(|action| action.starts_with(INSTALL_ACTION_PREFIX)) {
        return Err(refuse(reviewed, "job actions are reviewed"));
    }
    require_pin(reviewed, INSTALL_ACTION, action)?;
    if !mapping_has_exact_fields(step, &["name", "uses", "with"]) {
        return Err(refuse(reviewed, "tool install step fields are reviewed"));
    }
    if !mapping_has_exact_fields(&step["with"], &["tool"]) {
        return Err(refuse(
            reviewed,
            "tool install inputs are exactly the reviewed tool list",
        ));
    }
    let observed = step["with"]["tool"].as_str();
    if observed == Some(reviewed.tools) {
        Ok(JobAction::ToolInstall)
    } else {
        Err(DocumentationError::RepositoryValue {
            path: CI_PATH,
            field: reviewed.tool_field,
            expected: reviewed.tools,
            observed: observed.map(str::to_owned),
        })
    }
}

fn require_pin(
    reviewed: &ToolInstallJob,
    expected: &'static str,
    observed: Option<&str>,
) -> Result<(), DocumentationError> {
    if observed == Some(expected) {
        Ok(())
    } else {
        Err(DocumentationError::RepositoryValue {
            path: CI_PATH,
            field: reviewed.action_field,
            expected,
            observed: observed.map(str::to_owned),
        })
    }
}

fn refuse(reviewed: &ToolInstallJob, requirement: &'static str) -> DocumentationError {
    DocumentationError::RepositoryContractAt {
        path: CI_PATH,
        subject: reviewed.subject.to_owned(),
        requirement,
    }
}

/// One admitted action step of a tool-install job.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum JobAction {
    /// The pinned repository checkout.
    Checkout,
    /// The pinned install action with its reviewed tool list.
    ToolInstall,
}
