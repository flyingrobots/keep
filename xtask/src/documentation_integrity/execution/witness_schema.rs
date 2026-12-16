//! This module owns JSON Schema validation of the Architecture Witness
//! fixtures with the pinned Ajv command line.
//!
//! The schema describes a Parley-vous result line, so a golden witness is
//! validated inside one: every fixture in [`ACCEPTED`] must be reported
//! valid by one Draft 2020-12 run in strict mode, and every fixture in
//! [`REJECTED`] must be reported invalid by a run of its own. A rejected
//! fixture must exit with code 1 and print its own `invalid` line, so a
//! schema that fails to compile, which also exits with code 1, is not
//! mistaken for a rejection. The fixtures and the outcomes the canonical
//! decoder gives them are described in
//! `conformance/architecture-witness/v1/README.md` (section "Schema-validation
//! fixtures").
//!
//! Each run is one bounded tool execution through the corpus-guarded runner,
//! against the repository snapshot.

use crate::bounded_process::ProcessOutput;

use super::super::error::{DocumentationError, SchemaVerdict};
use super::{DocumentationTool, ToolRunner, admit_version, text_arguments};

/// Fixtures the schema must accept: the four golden witnesses inside result
/// lines, and the intentional differences the decoder refuses.
pub(super) const ACCEPTED: [&str; 11] = [
    "conformance/architecture-witness/v1/schema/accepted/clean.result.json",
    "conformance/architecture-witness/v1/schema/accepted/escaped.result.json",
    "conformance/architecture-witness/v1/schema/accepted/exception.result.json",
    "conformance/architecture-witness/v1/schema/accepted/violation.result.json",
    "conformance/architecture-witness/v1/schema/differences/c1-control-character.result.json",
    "conformance/architecture-witness/v1/schema/differences/duplicate-member.result.json",
    "conformance/architecture-witness/v1/schema/differences/multibyte-over-byte-bound.result.json",
    "conformance/architecture-witness/v1/schema/differences/noncanonical-whitespace.result.json",
    "conformance/architecture-witness/v1/schema/differences/parent-segment-path.result.json",
    "conformance/architecture-witness/v1/schema/differences/unknown-member.result.json",
    "conformance/architecture-witness/v1/schema/differences/unsorted-violations.result.json",
];

/// Fixtures the schema must reject: result lines that break one schema
/// constraint, and the bare golden witnesses, which are not result lines.
pub(super) const REJECTED: [&str; 8] = [
    "conformance/architecture-witness/v1/schema/rejected/empty-governed-modules.result.json",
    "conformance/architecture-witness/v1/schema/rejected/rule-version-over-u32.result.json",
    "conformance/architecture-witness/v1/schema/rejected/unknown-tree-state.result.json",
    "conformance/architecture-witness/v1/schema/rejected/uppercase-policy-digest.result.json",
    "conformance/architecture-witness/v1/clean.witness.json",
    "conformance/architecture-witness/v1/escaped.witness.json",
    "conformance/architecture-witness/v1/exception.witness.json",
    "conformance/architecture-witness/v1/violation.witness.json",
];

/// Admits the validator's version, then requires every listed outcome.
pub(super) fn check(runner: &mut impl ToolRunner) -> Result<(), DocumentationError> {
    admit_version(runner, DocumentationTool::Ajv)?;
    require_accepted(runner)?;
    for path in REJECTED {
        require_rejected(runner, path)?;
    }
    Ok(())
}

fn require_accepted(runner: &mut impl ToolRunner) -> Result<(), DocumentationError> {
    let (output, stderr) = validate(runner, &ACCEPTED)?;
    // Name the first fixture not reported valid; a run that failed after
    // reporting every fixture valid is charged to the first.
    let unreported = ACCEPTED
        .into_iter()
        .find(|path| !reports(&stderr, path, "valid"));
    match (unreported, output.succeeded) {
        (None, true) => Ok(()),
        (Some(path), _) => Err(outcome(path, SchemaVerdict::Accepted, output.code, stderr)),
        (None, false) => Err(outcome(
            ACCEPTED[0],
            SchemaVerdict::Accepted,
            output.code,
            stderr,
        )),
    }
}

fn require_rejected(
    runner: &mut impl ToolRunner,
    path: &'static str,
) -> Result<(), DocumentationError> {
    let (output, stderr) = validate(runner, &[path])?;
    if !output.succeeded && output.code == Some(1) && reports(&stderr, path, "invalid") {
        Ok(())
    } else {
        Err(outcome(path, SchemaVerdict::Rejected, output.code, stderr))
    }
}

/// Runs one validation over `paths` and returns its result and diagnostics.
fn validate(
    runner: &mut impl ToolRunner,
    paths: &[&str],
) -> Result<(ProcessOutput, String), DocumentationError> {
    let mut arguments = text_arguments(DocumentationTool::Ajv.check_prefix());
    arguments.extend(paths.iter().map(|path| (*path).to_owned()));
    let mut output = runner.capture(DocumentationTool::Ajv, &arguments)?;
    let stderr = String::from_utf8(std::mem::take(&mut output.stderr)).map_err(|source| {
        DocumentationError::ToolOutputEncoding {
            program: DocumentationTool::Ajv.program(),
            stream: "stderr",
            source,
        }
    })?;
    Ok((output, stderr))
}

/// Whether the validator printed exactly `<path> <verdict>` on one line.
fn reports(stderr: &str, path: &str, verdict: &str) -> bool {
    stderr.lines().any(|line| {
        line.strip_prefix(path)
            .and_then(|rest| rest.strip_prefix(' '))
            == Some(verdict)
    })
}

const fn outcome(
    path: &'static str,
    expected: SchemaVerdict,
    code: Option<i32>,
    stderr: String,
) -> DocumentationError {
    DocumentationError::SchemaOutcome {
        path,
        expected,
        code,
        stderr,
    }
}

#[cfg(test)]
#[path = "witness_schema/tests.rs"]
mod tests;
