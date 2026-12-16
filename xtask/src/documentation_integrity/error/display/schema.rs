//! This module owns human-readable witness schema validation diagnostics.

use std::fmt;

use crate::diagnostic::escaped_controls;

use super::super::{SchemaVerdict, WitnessSchemaFailure};

/// Formats one witness schema validation failure.
///
/// Each stable prefix names the failure class, and the fixture path where
/// one is known. The adapter's diagnostics and reports follow with control
/// characters escaped.
pub(super) fn schema_failure(
    formatter: &mut fmt::Formatter<'_>,
    failure: &WitnessSchemaFailure,
) -> fmt::Result {
    match failure {
        WitnessSchemaFailure::Outcome {
            path,
            expected,
            stderr,
        } => outcome(formatter, path, *expected, stderr),
        WitnessSchemaFailure::Compilation { stderr } => {
            formatter
                .write_str("the witness schema does not compile, so no fixture was judged: ")?;
            escaped_controls(formatter, stderr)
        }
        WitnessSchemaFailure::Infrastructure { code, stderr } => {
            formatter.write_str("the witness schema validator could not complete (")?;
            match code {
                Some(code) => write!(formatter, "exit code {code}")?,
                None => formatter.write_str("no exit code")?,
            }
            formatter.write_str("): ")?;
            escaped_controls(formatter, stderr)
        }
        WitnessSchemaFailure::Report { expected, observed } => {
            formatter
                .write_str("the witness schema validator broke its report contract: expected ")?;
            escaped_controls(formatter, expected)?;
            formatter.write_str(", observed ")?;
            escaped_controls(formatter, observed)
        }
    }
}

fn outcome(
    formatter: &mut fmt::Formatter<'_>,
    path: &str,
    expected: SchemaVerdict,
    stderr: &str,
) -> fmt::Result {
    let (listed, observed) = match expected {
        SchemaVerdict::Accepted => ("valid", "invalid"),
        SchemaVerdict::Rejected => ("invalid", "valid"),
    };
    write!(
        formatter,
        "witness schema fixture `{path}` is listed as {listed}, but the validator reported it {observed}: "
    )?;
    escaped_controls(formatter, stderr)
}
