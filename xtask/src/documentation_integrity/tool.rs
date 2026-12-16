//! This module owns admitted documentation-tool versions and arguments.

use super::error::DocumentationError;

/// The witness schema the Ajv command line validates against.
const WITNESS_SCHEMA_PATH: &str =
    "docs/formats/architecture-witness/keep.architecture.witness.schema.json";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum DocumentationTool {
    Actionlint,
    /// `@jirutka/ajv-cli` over the pinned `ajv`, the JSON Schema validator.
    Ajv,
    Lychee,
    Markdownlint,
}

impl DocumentationTool {
    pub(super) const fn program(self) -> &'static str {
        match self {
            Self::Actionlint => "actionlint",
            Self::Ajv => "ajv",
            Self::Lychee => "lychee",
            Self::Markdownlint => "markdownlint-cli2",
        }
    }

    pub(super) const fn install_version(self) -> &'static str {
        match self {
            Self::Actionlint => "1.7.12",
            Self::Ajv => "6.0.0",
            Self::Lychee => "0.21.0",
            Self::Markdownlint => "0.24.2",
        }
    }

    pub(super) const fn expected_version(self) -> &'static str {
        match self {
            Self::Actionlint => "1.7.12",
            Self::Ajv => "@jirutka/ajv-cli 6.0.0",
            Self::Lychee => "lychee 0.21.0",
            Self::Markdownlint => "markdownlint-cli2 v0.24.2 (markdownlint v0.42.2)",
        }
    }

    pub(super) const fn version_arguments(self) -> &'static [&'static str] {
        match self {
            Self::Actionlint => &["-version"],
            Self::Ajv | Self::Lychee => &["--version"],
            Self::Markdownlint => &["--no-globs", "--version"],
        }
    }

    pub(super) const fn check_prefix(self) -> &'static [&'static str] {
        match self {
            Self::Actionlint => &["-shellcheck=", "-pyflakes="],
            Self::Ajv => &[
                "validate",
                "--spec",
                "draft2020",
                "--strict",
                "true",
                "--all-errors",
                "--errors",
                "jsonpath",
                "-s",
                WITNESS_SCHEMA_PATH,
                "--",
            ],
            Self::Lychee => &[
                "--offline",
                "--include-fragments",
                "--no-progress",
                "--format",
                "detailed",
                "--",
            ],
            Self::Markdownlint => &["--no-globs", "--"],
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
