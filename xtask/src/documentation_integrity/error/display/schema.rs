//! This module owns human-readable witness schema validation diagnostics.

use std::fmt;

use crate::diagnostic::escaped_controls;

use super::super::{DocumentationError, SchemaVerdict};

/// Formats a schema fixture the validator did not judge as listed.
///
/// The stable prefix names the fixture path and the listed outcome. The exit
/// code and the validator's diagnostics follow, with control characters
/// escaped. Any other error is not this formatter's and is refused.
pub(super) fn schema_outcome(
    formatter: &mut fmt::Formatter<'_>,
    error: &DocumentationError,
) -> fmt::Result {
    let DocumentationError::SchemaOutcome {
        path,
        expected,
        code,
        stderr,
    } = error
    else {
        return Err(fmt::Error);
    };
    let listed = match expected {
        SchemaVerdict::Accepted => "valid",
        SchemaVerdict::Rejected => "invalid and nothing else",
    };
    write!(
        formatter,
        "witness schema fixture `{path}` is listed as {listed}, but ajv exited with "
    )?;
    match code {
        Some(code) => write!(formatter, "code {code}")?,
        None => formatter.write_str("no code")?,
    }
    formatter.write_str(": ")?;
    escaped_controls(formatter, stderr)
}
