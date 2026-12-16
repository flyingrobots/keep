//! This module owns the witness schema validation policy evidence.
//!
//! A scripted runner stands in for Ajv and answers each call with a stated
//! output, so each law fixes which validator reports are admitted as the
//! listed outcome. The real validator runs in the documentation-integrity
//! check itself.

use std::collections::{BTreeSet, VecDeque};
use std::fs;
use std::path::Path;

use crate::bounded_process::ProcessOutput;
use crate::documentation_integrity::error::{DocumentationError, SchemaVerdict};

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
        assert_eq!(tool, DocumentationTool::Ajv);
        self.calls.push(arguments.to_vec());
        self.outputs
            .pop_front()
            .ok_or(DocumentationError::EnvironmentUnavailable(
                "scripted output",
            ))
    }
}

fn output(code: i32, stderr: &str) -> ProcessOutput {
    ProcessOutput {
        code: Some(code),
        succeeded: code == 0,
        stdout: Vec::new(),
        stderr: stderr.as_bytes().to_vec(),
    }
}

fn version() -> ProcessOutput {
    ProcessOutput {
        stdout: b"@jirutka/ajv-cli 6.0.0\n".to_vec(),
        ..output(0, "")
    }
}

fn all_valid() -> ProcessOutput {
    let lines = ACCEPTED.map(|path| format!("{path} valid\n")).concat();
    output(0, &lines)
}

fn invalid(path: &str) -> ProcessOutput {
    output(1, &format!("{path} invalid\n"))
}

/// The outputs of a run in which every fixture is judged as listed.
fn as_listed() -> VecDeque<ProcessOutput> {
    [version(), all_valid()]
        .into_iter()
        .chain(REJECTED.map(invalid))
        .collect()
}

/// [`as_listed`] with the output at `index` replaced.
fn as_listed_except(index: usize, replacement: ProcessOutput) -> VecDeque<ProcessOutput> {
    let mut outputs = as_listed();
    if let Some(slot) = outputs.get_mut(index) {
        *slot = replacement;
    }
    outputs
}

fn run(outputs: VecDeque<ProcessOutput>) -> (Result<(), DocumentationError>, Vec<Vec<String>>) {
    let mut runner = ScriptedRunner {
        calls: Vec::new(),
        outputs,
    };
    let result = super::check(&mut runner);
    (result, runner.calls)
}

#[test]
fn every_fixture_judged_as_listed_is_admitted_with_one_run_per_rejection() {
    let (result, calls) = run(as_listed());
    assert!(result.is_ok());
    assert_eq!(calls.len(), 2 + REJECTED.len());
    let mut accepted = DocumentationTool::Ajv
        .check_prefix()
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>();
    accepted.extend(ACCEPTED.map(str::to_owned));
    assert_eq!(calls.get(1), Some(&accepted));
    assert_eq!(
        calls.last().and_then(|call| call.last()),
        REJECTED.last().map(|path| (*path).to_owned()).as_ref()
    );
}

#[test]
fn an_accepted_fixture_without_its_valid_line_is_refused_by_name() {
    let missing = ACCEPTED[4];
    let lines = ACCEPTED
        .iter()
        .filter(|path| **path != missing)
        .map(|path| format!("{path} valid\n"))
        .collect::<Vec<_>>()
        .concat();
    let (result, _) = run(as_listed_except(1, output(0, &lines)));
    assert!(matches!(
        result,
        Err(DocumentationError::SchemaOutcome {
            path,
            expected: SchemaVerdict::Accepted,
            code: Some(0),
            ..
        }) if path == missing
    ));
}

#[test]
fn a_rejected_fixture_the_validator_accepts_is_refused_by_name() {
    let accepted = output(0, &format!("{} valid\n", REJECTED[0]));
    let (result, _) = run(as_listed_except(2, accepted));
    assert!(matches!(
        result,
        Err(DocumentationError::SchemaOutcome {
            path,
            expected: SchemaVerdict::Rejected,
            code: Some(0),
            ..
        }) if path == REJECTED[0]
    ));
}

/// A schema that fails to compile also exits with code 1, without the
/// fixture's `invalid` line; that is not a rejection.
#[test]
fn a_validator_failure_without_an_invalid_line_is_not_a_rejection() {
    let failure = output(1, "ajv: schema.json: strict mode: unknown keyword\n");
    let (result, _) = run(as_listed_except(2, failure));
    assert!(matches!(
        result,
        Err(DocumentationError::SchemaOutcome {
            expected: SchemaVerdict::Rejected,
            code: Some(1),
            ..
        })
    ));
}

#[test]
fn an_unreviewed_validator_version_stops_before_validation() {
    let unreviewed = ProcessOutput {
        stdout: b"ajv-cli 5.0.0\n".to_vec(),
        ..output(0, "")
    };
    let (result, calls) = run(as_listed_except(0, unreviewed));
    assert!(matches!(
        result,
        Err(DocumentationError::VersionMismatch { program: "ajv", .. })
    ));
    assert_eq!(calls.len(), 1);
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
