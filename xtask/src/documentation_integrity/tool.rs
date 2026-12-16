//! This module owns admitted documentation-tool versions and arguments.

use super::error::DocumentationError;

/// The witness schema the adapter compiles.
const WITNESS_SCHEMA_PATH: &str =
    "docs/formats/architecture-witness/keep.architecture.witness.schema.json";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum DocumentationTool {
    Actionlint,
    Lychee,
    Markdownlint,
    /// `scripts/documentation-tools/keep-witness-schema.mjs`, which wires the
    /// pinned `ajv` to the witness schema and its fixtures.
    WitnessSchema,
}

impl DocumentationTool {
    pub(super) const fn program(self) -> &'static str {
        match self {
            Self::Actionlint => "actionlint",
            Self::Lychee => "lychee",
            Self::Markdownlint => "markdownlint-cli2",
            Self::WitnessSchema => "keep-witness-schema",
        }
    }

    pub(super) const fn install_version(self) -> &'static str {
        match self {
            Self::Actionlint => "1.7.12",
            Self::Lychee => "0.21.0",
            Self::Markdownlint => "0.24.2",
            Self::WitnessSchema => "1 (ajv 8.20.0)",
        }
    }

    pub(super) const fn expected_version(self) -> &'static str {
        match self {
            Self::Actionlint => "1.7.12",
            Self::Lychee => "lychee 0.21.0",
            Self::Markdownlint => "markdownlint-cli2 v0.24.2 (markdownlint v0.42.2)",
            Self::WitnessSchema => "keep-witness-schema 1 (ajv 8.20.0)",
        }
    }

    pub(super) const fn version_arguments(self) -> &'static [&'static str] {
        match self {
            Self::Actionlint => &["-version"],
            Self::Lychee | Self::WitnessSchema => &["--version"],
            Self::Markdownlint => &["--no-globs", "--version"],
        }
    }

    pub(super) const fn check_prefix(self) -> &'static [&'static str] {
        match self {
            Self::Actionlint => &["-shellcheck=", "-pyflakes="],
            Self::Lychee => &[
                "--offline",
                "--include-fragments",
                "--no-progress",
                "--format",
                "detailed",
                "--",
            ],
            Self::Markdownlint => &["--no-globs", "--"],
            Self::WitnessSchema => &[WITNESS_SCHEMA_PATH],
        }
    }

    pub(super) fn admit_version(self, observed: &str) -> Result<(), DocumentationError> {
        let expected = self.expected_version();
        if observed == expected {
            Ok(())
        } else {
            Err(DocumentationError::VersionMismatch {
                program: self.program(),
                expected,
                observed: observed.to_owned(),
            })
        }
    }
}

#[cfg(test)]
#[path = "tool/tests.rs"]
mod tests;
