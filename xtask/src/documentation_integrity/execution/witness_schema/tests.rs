//! This module owns the witness schema validation policy evidence.
//!
//! A scripted runner stands in for the `keep-witness-schema` adapter and
//! answers each call with a stated exit code and report, so each law fixes
//! which adapter answers are admitted as the listed outcome and which
//! failure class every other answer is. The real adapter and Ajv run in the
//! documentation-integrity check itself.

use std::collections::{BTreeSet, VecDeque};
use std::fs;
use std::path::Path;

use crate::bounded_process::ProcessOutput;
use crate::documentation_integrity::error::{
    DocumentationError, SchemaVerdict, WitnessSchemaFailure,
};

use super::super::{DocumentationTool, ToolRunner};
use super::{ACCEPTED, REJECTED};

const FIXTURES: &str = "conformance/architecture-witness/v1/schema";

struct ScriptedRunner {
    calls: Vec<Vec<String>>,
    outputs: VecDeque<ProcessOutput>,
}

impl ToolRunner for ScriptedRunner {
    fn capture(
        &mut self,
        tool: DocumentationTool,
        arguments: &[String],
    ) -> Result<ProcessOutput, DocumentationError> {
        assert_eq!(tool, DocumentationTool::WitnessSchema);
        self.calls.push(arguments.to_vec());
        self.outputs
            .pop_front()
            .ok_or(DocumentationError::EnvironmentUnavailable(
                "scripted output",
            ))
    }
}

fn output(code: Option<i32>, stdout: &str, stderr: &str) -> ProcessOutput {
    ProcessOutput {
        code,
        succeeded: code == Some(0),
        stdout: stdout.as_bytes().to_vec(),
        stderr: stderr.as_bytes().to_vec(),
    }
}

fn version() -> ProcessOutput {
    output(Some(0), "keep-witness-schema 1 (ajv 8.20.0)\n", "")
}

fn line(path: &str, valid: bool) -> String {
    format!("{{\"path\":\"{path}\",\"valid\":{valid}}}\n")
}

/// The report of a run in which every fixture is judged as listed.
fn listed_report() -> Vec<String> {
    ACCEPTED
        .map(|path| line(path, true))
        .into_iter()
        .chain(REJECTED.map(|path| line(path, false)))
        .collect()
}

fn run(outputs: [ProcessOutput; 2]) -> (Result<(), DocumentationError>, Vec<Vec<String>>) {
    let mut runner = ScriptedRunner {
        calls: Vec::new(),
        outputs: outputs.into(),
    };
    let result = super::check(&mut runner);
    (result, runner.calls)
}

fn validation(
    code: Option<i32>,
    report: &[String],
    stderr: &str,
) -> Result<(), DocumentationError> {
    run([version(), output(code, &report.concat(), stderr)]).0
}

fn report_failure(result: Result<(), DocumentationError>) -> Option<(String, String)> {
    match result {
        Err(DocumentationError::WitnessSchema(WitnessSchemaFailure::Report {
            expected,
            observed,
        })) => Some((expected, observed)),
        _ => None,
    }
}

#[test]
fn every_fixture_judged_as_listed_is_admitted_in_one_validation_run() {
    let (result, calls) = run([version(), output(Some(1), &listed_report().concat(), "")]);
    assert!(result.is_ok());
    let mut expected =
        vec!["docs/formats/architecture-witness/keep.architecture.witness.schema.json".to_owned()];
    expected.extend(
        ACCEPTED
            .iter()
            .chain(&REJECTED)
            .map(|path| (*path).to_owned()),
    );
    assert_eq!(calls, [vec!["--version".to_owned()], expected]);
}

#[test]
fn an_accepted_fixture_reported_invalid_is_refused_by_name() {
    let mut report = listed_report();
    let path = ACCEPTED[4];
    if let Some(slot) = report.get_mut(4) {
        *slot = line(path, false);
    }
    let result = validation(Some(1), &report, "ajv: /value/zone: must be string\n");
    assert!(matches!(
        result,
        Err(DocumentationError::WitnessSchema(WitnessSchemaFailure::Outcome {
            path: refused,
            expected: SchemaVerdict::Accepted,
            stderr,
        })) if refused == path && stderr.contains("must be string")
    ));
}

#[test]
fn a_rejected_fixture_reported_valid_is_refused_by_name() {
    let mut report = listed_report();
    if let Some(slot) = report.get_mut(ACCEPTED.len()) {
        *slot = line(REJECTED[0], true);
    }
    let result = validation(Some(1), &report, "");
    assert!(matches!(
        result,
        Err(DocumentationError::WitnessSchema(WitnessSchemaFailure::Outcome {
            path,
            expected: SchemaVerdict::Rejected,
            ..
        })) if path == REJECTED[0]
    ));
}

/// A schema that does not compile judges no fixture, so it can never stand
/// in for the rejections the listed fixtures expect.
#[test]
fn a_schema_that_fails_to_compile_is_not_a_rejection() {
    let stderr = "strict mode: required property \"t\" is not defined\n";
    let result = validation(Some(2), &[], stderr);
    assert!(matches!(
        result,
        Err(DocumentationError::WitnessSchema(WitnessSchemaFailure::Compilation {
            stderr: observed,
        })) if observed == stderr
    ));
}

/// The adapter stops at the first fixture it cannot read; the fixtures it
/// judged before do not make the run a rejection.
#[test]
fn a_missing_fixture_is_an_infrastructure_failure() {
    let report = listed_report();
    let judged = report.get(..ACCEPTED.len() + 1).unwrap_or_default();
    let stderr = "keep-witness-schema: ENOENT: no such file or directory\n";
    let result = validation(Some(3), judged, stderr);
    assert!(matches!(
        result,
        Err(DocumentationError::WitnessSchema(
            WitnessSchemaFailure::Infrastructure { code: Some(3), .. }
        ))
    ));
}

#[test]
fn an_unlisted_exit_code_or_a_signal_is_an_infrastructure_failure() {
    for code in [Some(4), Some(127), None] {
        let result = validation(code, &listed_report(), "");
        assert!(
            matches!(
                result,
                Err(DocumentationError::WitnessSchema(WitnessSchemaFailure::Infrastructure {
                    code: observed,
                    ..
                })) if observed == code
            ),
            "{code:?} is an infrastructure failure"
        );
    }
}

#[test]
fn an_exit_code_that_disagrees_with_the_report_is_refused() {
    let all_valid = ACCEPTED
        .iter()
        .chain(&REJECTED)
        .map(|path| line(path, true))
        .collect::<Vec<_>>();
    for (code, report) in [(Some(0), listed_report()), (Some(1), all_valid)] {
        let failure = report_failure(validation(code, &report, ""));
        assert!(failure.is_some(), "exit {code:?} disagrees with its report");
    }
}

#[test]
fn a_report_that_omits_or_reorders_a_fixture_is_refused() {
    let listed = listed_report();
    let mut omitted = listed.clone();
    omitted.pop();
    let mut reordered = listed.clone();
    reordered.swap(0, 1);
    let mut extended = listed;
    extended.push(line(ACCEPTED[0], true));
    for report in [omitted, reordered, extended] {
        assert!(report_failure(validation(Some(1), &report, "")).is_some());
    }
}

#[test]
fn a_report_line_outside_the_narrow_form_is_refused_with_the_line() {
    let widened = format!(
        "{{\"path\":\"{}\",\"valid\":true,\"errors\":[]}}\n",
        ACCEPTED[0]
    );
    let spaced = format!("{{\"path\": \"{}\", \"valid\": true}}\n", ACCEPTED[0]);
    for replacement in [widened, spaced] {
        let mut report = listed_report();
        if let Some(slot) = report.first_mut() {
            slot.clone_from(&replacement);
        }
        let failure = report_failure(validation(Some(1), &report, ""));
        assert_eq!(
            failure.map(|(_, observed)| observed),
            Some(replacement.trim_end().to_owned())
        );
    }
}

#[test]
fn an_unreviewed_adapter_version_stops_before_validation() {
    let unreviewed = output(Some(0), "keep-witness-schema 1 (ajv 8.17.1)\n", "");
    let (result, calls) = run([unreviewed, output(Some(1), &listed_report().concat(), "")]);
    assert!(matches!(
        result,
        Err(DocumentationError::VersionMismatch {
            program: "keep-witness-schema",
            ..
        })
    ));
    assert_eq!(calls.len(), 1);
}

/// The report is matched byte for byte against lines built from the listed
/// paths, which is sound only while no listed path needs JSON escaping.
#[test]
fn every_listed_fixture_path_is_reported_without_json_escaping() {
    for path in ACCEPTED.iter().chain(&REJECTED) {
        assert!(
            path.bytes().all(|byte| byte.is_ascii_lowercase()
                || byte.is_ascii_digit()
                || b"/._-".contains(&byte)),
            "{path} needs no escaping"
        );
    }
}

/// Every committed schema fixture is validated, and every listed fixture
/// exists, so no fixture can escape validation by omission.
#[test]
fn the_listed_fixtures_are_exactly_the_committed_ones() -> Result<(), Box<dyn std::error::Error>> {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or("the xtask manifest has no repository parent")?;
    let mut committed = BTreeSet::new();
    for directory in ["accepted", "differences", "rejected"] {
        for entry in fs::read_dir(repository.join(FIXTURES).join(directory))? {
            let name = entry?
                .file_name()
                .into_string()
                .map_err(|_| "a fixture name is not UTF-8")?;
            committed.insert(format!("{FIXTURES}/{directory}/{name}"));
        }
    }
    let listed = ACCEPTED
        .iter()
        .chain(&REJECTED)
        .filter(|path| path.starts_with(FIXTURES))
        .map(|path| (*path).to_owned())
        .collect::<BTreeSet<_>>();
    assert_eq!(listed, committed);
    for path in ACCEPTED.iter().chain(&REJECTED) {
        assert!(repository.join(path).is_file(), "{path} exists");
    }
    Ok(())
}
