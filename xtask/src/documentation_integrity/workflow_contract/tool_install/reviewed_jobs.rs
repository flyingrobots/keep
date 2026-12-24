//! This module owns the reviewed tool-install jobs: which CI jobs the
//! tool-install contract covers and the exact install commands each admits.

const STRACE_INSTALL_COMMAND: &str =
    "sudo apt-get update\nsudo apt-get install --yes strace\nstrace --version";
/// The Btrfs tools a provisioned Btrfs campaign makes its image with.
const BTRFS_INSTALL_COMMAND: &str =
    "sudo apt-get update\nsudo apt-get install --yes btrfs-progs\nmkfs.btrfs --version";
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
pub(super) struct ToolInstallJob {
    /// Job identifier under the workflow's `jobs` mapping.
    pub(super) job: &'static str,
    /// Diagnostic location of the job.
    pub(super) subject: &'static str,
    /// Diagnostic location of the job's runner selection.
    pub(super) runs_on_field: &'static str,
    /// Job keys refused with their observed value, each with its diagnostic
    /// location. [`REVIEWED_JOB_KEYS`] refuses them too; these keep the
    /// more precise diagnostic. A job-level `if` is among them: a false
    /// condition skips the reviewed installs and every check in the job.
    pub(super) absent_fields: &'static [(&'static str, &'static str)],
    /// Diagnostic location of an action reference in the job.
    pub(super) action_field: &'static str,
    /// Diagnostic location of the install action's tool list.
    pub(super) tool_field: &'static str,
    /// The exact admitted `tool` input, versions included; `None` when the
    /// job installs nothing through the install action.
    pub(super) tools: Option<&'static str>,
    /// The exact admitted `run` bodies that install tools.
    pub(super) install_commands: &'static [&'static str],
    /// Admitted `run` bodies that must each appear exactly once.
    pub(super) required_commands: &'static [&'static str],
}

pub(super) const REVIEWED_JOBS: &[ToolInstallJob] = &[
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
    ToolInstallJob {
        job: "filesystem-campaigns",
        subject: "jobs.filesystem-campaigns",
        runs_on_field: "jobs.filesystem-campaigns.runs-on",
        absent_fields: &[
            ("if", "jobs.filesystem-campaigns.if"),
            ("permissions", "jobs.filesystem-campaigns.permissions"),
            (
                "continue-on-error",
                "jobs.filesystem-campaigns.continue-on-error",
            ),
        ],
        action_field: "jobs.filesystem-campaigns.steps.uses",
        tool_field: "jobs.filesystem-campaigns.steps.with.tool",
        tools: None,
        install_commands: &[BTRFS_INSTALL_COMMAND],
        required_commands: &[],
    },
];
