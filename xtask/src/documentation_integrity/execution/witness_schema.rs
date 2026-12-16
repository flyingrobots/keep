//! This module owns JSON Schema validation of the Architecture Witness
//! fixtures through the `keep-witness-schema` adapter.
//!
//! The adapter, `scripts/documentation-tools/keep-witness-schema.mjs`, wires
//! the pinned Ajv to files and judges nothing itself: it compiles the schema
//! once as Draft 2020-12 in strict mode, validates each fixture it is given,
//! and prints one report line per fixture, `{"path":P,"valid":B}`, in order.
//! Its exit code is 0 when every fixture is valid, 1 when at least one is
//! invalid, 2 when the schema does not compile, and 3 for any other failure.
//!
//! This runner validates every listed fixture in one run and holds the
//! adapter to that contract: exit code 2 is a compilation failure and exit
//! code 3, any other code, or a signal is an infrastructure failure, so
//! neither can stand in for a fixture's listed rejection. Under exit code 0
//! or 1 the report must name every listed fixture once, in order, in the
//! narrow form above, and agree with the exit code; then each fixture's
//! verdict must be its listed one. The schema describes a Parley-vous result
//! line, so a golden witness is validated inside one. The fixtures and the
//! outcomes the canonical decoder gives them are described in
//! `conformance/architecture-witness/v1/README.md` (section "Schema-validation
//! fixtures").
//!
//! Each run is one bounded tool execution through the corpus-guarded runner,
//! against the repository snapshot.

use super::super::error::{DocumentationError, SchemaVerdict, WitnessSchemaFailure};
use super::{DocumentationTool, ToolRunner, admit_version, text_arguments};

const TOOL: DocumentationTool = DocumentationTool::WitnessSchema;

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

/// Admits the adapter's version, then requires every listed outcome.
pub(super) fn check(runner: &mut impl ToolRunner) -> Result<(), DocumentationError> {
    admit_version(runner, TOOL)?;
    let listed = ACCEPTED
        .map(|path| (path, SchemaVerdict::Accepted))
        .into_iter()
        .chain(REJECTED.map(|path| (path, SchemaVerdict::Rejected)));
    let mut arguments = text_arguments(TOOL.check_prefix());
    arguments.extend(listed.clone().map(|(path, _)| path.to_owned()));
    let output = runner.capture(TOOL, &arguments)?;
    let stdout = utf8(output.stdout, "stdout")?;
    let stderr = utf8(output.stderr, "stderr")?;
    let any_invalid = exit_verdict(output.code, &stderr)?;
    let verdicts = reported_verdicts(&stdout, listed.clone().map(|(path, _)| path))?;
    let reported_invalid = verdicts.contains(&SchemaVerdict::Rejected);
    if reported_invalid != any_invalid {
        return Err(failure(WitnessSchemaFailure::Report {
            expected: format!("exit code {}", u8::from(reported_invalid)),
            observed: format!("exit code {}", u8::from(any_invalid)),
        }));
    }
    match listed
        .zip(verdicts)
        .find(|((_, expected), observed)| expected != observed)
    {
        None => Ok(()),
        Some(((path, expected), _)) => Err(failure(WitnessSchemaFailure::Outcome {
            path,
            expected,
            stderr,
        })),
    }
}

/// Whether the exit code says some fixture is invalid; exit codes 2 and 3,
/// any other code, and a signal are failures that judged no listed outcome.
fn exit_verdict(code: Option<i32>, stderr: &str) -> Result<bool, DocumentationError> {
    let stderr = stderr.to_owned();
    match code {
        Some(0) => Ok(false),
        Some(1) => Ok(true),
        Some(2) => Err(failure(WitnessSchemaFailure::Compilation { stderr })),
        code => Err(failure(WitnessSchemaFailure::Infrastructure {
            code,
            stderr,
        })),
    }
}

/// Reads one verdict per listed path from the report, in listed order.
///
/// Each line must equal `{"path":P,"valid":true}` or the same with `false`,
/// byte for byte; listed paths need no JSON escaping, which a test of the
/// listed paths fixes.
fn reported_verdicts<'listed>(
    report: &str,
    paths: impl Iterator<Item = &'listed str>,
) -> Result<Vec<SchemaVerdict>, DocumentationError> {
    let mut lines = report.lines();
    let mut verdicts = Vec::new();
    for path in paths {
        let accepted = format!("{{\"path\":\"{path}\",\"valid\":true}}");
        let rejected = format!("{{\"path\":\"{path}\",\"valid\":false}}");
        let verdict = match lines.next() {
            Some(line) if line == accepted => SchemaVerdict::Accepted,
            Some(line) if line == rejected => SchemaVerdict::Rejected,
            observed => return Err(report_line(accepted, observed)),
        };
        verdicts.push(verdict);
    }
    match lines.next() {
        None => Ok(verdicts),
        observed => Err(report_line("the end of the report".to_owned(), observed)),
    }
}

fn report_line(expected: String, observed: Option<&str>) -> DocumentationError {
    failure(WitnessSchemaFailure::Report {
        expected,
        observed: observed.unwrap_or("the end of the report").to_owned(),
    })
}

fn utf8(bytes: Vec<u8>, stream: &'static str) -> Result<String, DocumentationError> {
    String::from_utf8(bytes).map_err(|source| DocumentationError::ToolOutputEncoding {
        program: TOOL.program(),
        stream,
        source,
    })
}

const fn failure(failure: WitnessSchemaFailure) -> DocumentationError {
    DocumentationError::WitnessSchema(failure)
}

#[cfg(test)]
#[path = "witness_schema/tests.rs"]
mod tests;
