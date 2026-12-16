//! This module owns the CI tool-install step contract.
//!
//! The `quality`, `debug-tests`, `release-tests` and `dependency-policy` jobs
//! install executables that the repository does not build. Their admitted
//! sources are recorded in `docs/dependencies/ci-installed-tools.md`; this
//! contract refuses a workflow whose action pins or tool inputs differ from
//! that record. The only other action admitted in these jobs is the reviewed
//! build cache of `build_cache`.

use yaml_rust2::{Yaml, YamlLoader};

use super::super::error::DocumentationError;
use super::build_cache;
use super::{CHECKOUT_ACTION, CHECKOUT_ACTION_PREFIX, CI_PATH, mapping_has_exact_fields};

const INSTALL_ACTION: &str = "taiki-e/install-action@ddbdb3c12fbe943b2930a6348dda5ca57d70454f";
const INSTALL_ACTION_PREFIX: &str = "taiki-e/install-action@";
/// Job fields that would redirect where or how an install step executes.
const OVERRIDING_JOB_FIELDS: &[&str] = &["env", "defaults", "container"];
/// The only job-level keys a covered job may carry: the ones the committed
/// jobs use. Any other key is refused, because the contract cannot say what
/// an unread key does to whether, where or how the reviewed steps run.
const REVIEWED_JOB_KEYS: &[&str] = &["name", "runs-on", "steps"];
/// A `run` body containing this word is treated as installing a tool.
const INSTALL_WORD: &str = "install";
/// The only runner the covered jobs may select.
const REVIEWED_RUNNER: &str = "ubuntu-latest";
/// Expected-value text for a job key that must not be present.
const ABSENT: &str = "absent";
const STRACE_INSTALL_COMMAND: &str =
    "sudo apt-get update\nsudo apt-get install --yes strace\nstrace --version";
/// The reviewed `b3sum` install: a release binary of the upstream BLAKE3
/// project, fetched by exact version over HTTPS and checked against a SHA-256
/// held here before it is installed. `sha256sum --check` fails the step on a
/// mismatch. The digest was computed locally from the downloaded asset; see
/// `docs/dependencies/ci-installed-tools.md` for how to update it.
const B3SUM_INSTALL_COMMAND: &str = concat!(
    "curl --proto '=https' --tlsv1.2 --fail --silent --show-error --location ",
    "--output \"$RUNNER_TEMP/b3sum\" ",
    "\"https://github.com/BLAKE3-team/BLAKE3/releases/download/1.8.5/b3sum_linux_x64_bin\"\n",
    "echo \"f50bce4fc682c2eba7e417fdc271c3e7ea6e9511568213878dbf2c115facf6f4  $RUNNER_TEMP/b3sum\" ",
    "| sha256sum --check --strict\n",
    "sudo install --mode 0755 \"$RUNNER_TEMP/b3sum\" /usr/local/bin/b3sum\n",
    "b3sum --version",
);

/// The reviewed tool installs of one CI job.
struct ToolInstallJob {
    /// Job identifier under the workflow's `jobs` mapping.
    job: &'static str,
    /// Diagnostic location of the job.
    subject: &'static str,
    /// Diagnostic location of the job's runner selection.
    runs_on_field: &'static str,
    /// Job keys refused with their observed value, each with its diagnostic
    /// location. [`REVIEWED_JOB_KEYS`] refuses them too; these keep the
    /// more precise diagnostic. A job-level `if` is among them: a false
    /// condition skips the reviewed installs and every check in the job.
    absent_fields: &'static [(&'static str, &'static str)],
    /// Diagnostic location of an action reference in the job.
    action_field: &'static str,
    /// Diagnostic location of the install action's tool list.
    tool_field: &'static str,
    /// The exact admitted `tool` input, versions included; `None` when the
    /// job installs nothing through the install action.
    tools: Option<&'static str>,
    /// The exact admitted `run` bodies that install tools.
    install_commands: &'static [&'static str],
    /// Admitted `run` bodies that must each appear exactly once.
    required_commands: &'static [&'static str],
}

const REVIEWED_JOBS: &[ToolInstallJob] = &[
    ToolInstallJob {
        job: "quality",
        subject: "jobs.quality",
        runs_on_field: "jobs.quality.runs-on",
        absent_fields: &[
            ("if", "jobs.quality.if"),
            ("permissions", "jobs.quality.permissions"),
            ("continue-on-error", "jobs.quality.continue-on-error"),
        ],
        action_field: "jobs.quality.steps.uses",
        tool_field: "jobs.quality.steps.with.tool",
        tools: None,
        install_commands: &[STRACE_INSTALL_COMMAND, B3SUM_INSTALL_COMMAND],
        required_commands: &[B3SUM_INSTALL_COMMAND],
    },
    ToolInstallJob {
        job: "debug-tests",
        subject: "jobs.debug-tests",
        runs_on_field: "jobs.debug-tests.runs-on",
        absent_fields: &[
            ("if", "jobs.debug-tests.if"),
            ("permissions", "jobs.debug-tests.permissions"),
            ("continue-on-error", "jobs.debug-tests.continue-on-error"),
        ],
        action_field: "jobs.debug-tests.steps.uses",
        tool_field: "jobs.debug-tests.steps.with.tool",
        tools: None,
        install_commands: &[STRACE_INSTALL_COMMAND, B3SUM_INSTALL_COMMAND],
        required_commands: &[B3SUM_INSTALL_COMMAND],
    },
    ToolInstallJob {
        job: "release-tests",
        subject: "jobs.release-tests",
        runs_on_field: "jobs.release-tests.runs-on",
        absent_fields: &[
            ("if", "jobs.release-tests.if"),
            ("permissions", "jobs.release-tests.permissions"),
            ("continue-on-error", "jobs.release-tests.continue-on-error"),
        ],
        action_field: "jobs.release-tests.steps.uses",
        tool_field: "jobs.release-tests.steps.with.tool",
        tools: None,
        install_commands: &[STRACE_INSTALL_COMMAND, B3SUM_INSTALL_COMMAND],
        required_commands: &[B3SUM_INSTALL_COMMAND],
    },
    ToolInstallJob {
        job: "dependency-policy",
        subject: "jobs.dependency-policy",
        runs_on_field: "jobs.dependency-policy.runs-on",
        absent_fields: &[
            ("if", "jobs.dependency-policy.if"),
            ("permissions", "jobs.dependency-policy.permissions"),
            (
                "continue-on-error",
                "jobs.dependency-policy.continue-on-error",
            ),
        ],
        action_field: "jobs.dependency-policy.steps.uses",
        tool_field: "jobs.dependency-policy.steps.with.tool",
        tools: Some("cargo-deny@0.18.9,cargo-audit@0.22.0"),
        install_commands: &[],
        required_commands: &[],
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
    admit_job_shape(reviewed, job)?;
    admit_job_keys(reviewed, job)?;
    let mut installs = 0_usize;
    let mut commands: Vec<&'static str> = Vec::new();
    for step in steps {
        if step["uses"].is_badvalue() {
            commands.extend(admit_run(reviewed, step)?);
        } else if admit_action(reviewed, step)? == JobAction::ToolInstall {
            installs = installs.saturating_add(1);
        }
    }
    if installs != usize::from(reviewed.tools.is_some()) {
        return Err(refuse(reviewed, "tool install action runs exactly once"));
    }
    require_each_command_once(reviewed, &commands)
}

/// Refuses a job in which a required reviewed command is absent or repeated.
fn require_each_command_once(
    reviewed: &ToolInstallJob,
    commands: &[&str],
) -> Result<(), DocumentationError> {
    let once = reviewed
        .required_commands
        .iter()
        .all(|required| commands.iter().filter(|seen| *seen == required).count() == 1);
    if once {
        Ok(())
    } else {
        Err(refuse(
            reviewed,
            "pinned b3sum install step runs exactly once",
        ))
    }
}

fn admit_job_shape(reviewed: &ToolInstallJob, job: &Yaml) -> Result<(), DocumentationError> {
    if job["runs-on"].as_str() != Some(REVIEWED_RUNNER) {
        return Err(DocumentationError::RepositoryValue {
            path: CI_PATH,
            field: reviewed.runs_on_field,
            expected: REVIEWED_RUNNER,
            observed: observed_text(&job["runs-on"]),
        });
    }
    for (key, field) in reviewed.absent_fields {
        if !job[*key].is_badvalue() {
            return Err(DocumentationError::RepositoryValue {
                path: CI_PATH,
                field,
                expected: ABSENT,
                observed: observed_text(&job[*key]),
            });
        }
    }
    Ok(())
}

/// Refuses the first job-level key outside [`REVIEWED_JOB_KEYS`], in document
/// order, naming it as the subject.
fn admit_job_keys(reviewed: &ToolInstallJob, job: &Yaml) -> Result<(), DocumentationError> {
    let Some(key) = first_field_outside(job, REVIEWED_JOB_KEYS) else {
        return Ok(());
    };
    Err(DocumentationError::RepositoryContractAt {
        path: CI_PATH,
        subject: format!("{}.{key}", reviewed.subject),
        requirement: "tool install job keys are exactly name, runs-on and steps",
    })
}

/// Returns the first key of `mapping`, in document order, that is not in
/// `reviewed`; `None` when every key is reviewed or `mapping` is no mapping.
fn first_field_outside<'a>(mapping: &'a Yaml, reviewed: &[&str]) -> Option<&'a str> {
    mapping.as_hash().and_then(|fields| {
        fields
            .keys()
            .map(|field| field.as_str().unwrap_or("non-string key"))
            .find(|field| !reviewed.contains(field))
    })
}

/// Renders an observed YAML value for a diagnostic; `None` when it is absent.
fn observed_text(value: &Yaml) -> Option<String> {
    if value.is_badvalue() {
        None
    } else if let Some(text) = value.as_str() {
        Some(text.to_owned())
    } else if let Some(flag) = value.as_bool() {
        Some(flag.to_string())
    } else if let Some(integer) = value.as_i64() {
        Some(integer.to_string())
    } else if let Yaml::Real(text) = value {
        Some(text.clone())
    } else if value.is_null() {
        Some("an empty value".to_owned())
    } else {
        Some("a non-scalar value".to_owned())
    }
}

/// Admits one `run` step; returns the reviewed command it matched, if any.
fn admit_run(
    reviewed: &ToolInstallJob,
    step: &Yaml,
) -> Result<Option<&'static str>, DocumentationError> {
    let Some(run) = step["run"].as_str() else {
        return Ok(None);
    };
    let run = run.trim_end_matches('\n');
    if !run.contains(INSTALL_WORD) {
        return Ok(None);
    }
    let Some(command) = reviewed
        .install_commands
        .iter()
        .find(|command| **command == run)
    else {
        return Err(refuse(
            reviewed,
            "run commands that install tools are reviewed",
        ));
    };
    // A reviewed body is only the reviewed command under the default shell,
    // environment and directory, so no other step field is admitted.
    let Some(field) = first_field_outside(step, &["name", "run"]) else {
        return Ok(Some(command));
    };
    Err(DocumentationError::RepositoryContractAt {
        path: CI_PATH,
        subject: format!("{}.steps.{field}", reviewed.subject),
        requirement: "installing run step fields are exactly name and run",
    })
}

fn admit_action(reviewed: &ToolInstallJob, step: &Yaml) -> Result<JobAction, DocumentationError> {
    let action = step["uses"].as_str();
    if action.is_some_and(|action| action.starts_with(CHECKOUT_ACTION_PREFIX)) {
        require_pin(reviewed, CHECKOUT_ACTION, action)?;
        return Ok(JobAction::Checkout);
    }
    if build_cache::is_cache_step(step) {
        require_pin(reviewed, build_cache::CACHE_ACTION, action)?;
        build_cache::admit(step).map_err(|requirement| refuse(reviewed, requirement))?;
        return Ok(JobAction::BuildCache);
    }
    let installs_through_action = reviewed.tools.is_some()
        && action.is_some_and(|action| action.starts_with(INSTALL_ACTION_PREFIX));
    if !installs_through_action {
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
    let expected = reviewed.tools.unwrap_or_default();
    if observed == Some(expected) {
        Ok(JobAction::ToolInstall)
    } else {
        Err(DocumentationError::RepositoryValue {
            path: CI_PATH,
            field: reviewed.tool_field,
            expected,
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
    /// The pinned build cache with its reviewed paths and key.
    BuildCache,
    /// The pinned install action with its reviewed tool list.
    ToolInstall,
}
