//! This module owns stable diagnostics for resource-profile refusals.

use std::fmt;
use std::io;

use crate::diagnostic::escaped_controls;

use super::{ProfileArgument, ResourceProfileError};
use crate::resource_profile::address_space_ceiling::AddressSpaceCeiling;

impl fmt::Display for ResourceProfileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CeilingNotEnforceable { ceiling } => unenforceable(formatter, *ceiling),
            Self::CeilingRefused { ceiling, source } => refused(formatter, *ceiling, source),
            Self::DeadlineExceeded { test, deadline } => {
                exceeded(formatter, test, format_args!("{deadline:?} deadline"))
            }
            Self::MemoryCeilingExceeded { test, ceiling } => {
                let limit = format_args!("{ceiling} address-space ceiling");
                exceeded(formatter, test, limit)
            }
            Self::OutputLimitExceeded {
                test,
                stream,
                maximum,
            } => exceeded(
                formatter,
                test,
                format_args!("{maximum}-byte {stream} bound"),
            ),
            Self::DeclaredSetDrift {
                declaration,
                missing,
                undeclared,
            } => drift(formatter, declaration, missing, undeclared),
            Self::DuplicateDeclaration { test } => {
                named(formatter, test)?;
                formatter.write_str(" is declared more than once")
            }
            Self::EmptyDeclaredSet => {
                formatter.write_str("a resource profile must declare at least one test")
            }
            Self::EnvironmentUnavailable { variable } => write!(
                formatter,
                "resource-profile environment variable `{variable}` is unavailable"
            ),
            Self::InvalidArgument { argument, observed } => {
                invalid_argument(formatter, *argument, observed.as_deref())
            }
            Self::NoTestExecuted { test } => {
                named(formatter, test)?;
                formatter.write_str(" did not execute under its resource profile")
            }
            Self::Process { action, source } => write!(formatter, "cannot {action}: {source}"),
            Self::Runner { action, source } => write!(formatter, "cannot {action}: {source}"),
            Self::TestExecutable(refusal) => write!(formatter, "{refusal}"),
            Self::TestFailed {
                test,
                code,
                stdout,
                stderr,
            } => failed(formatter, test, *code, stdout, stderr),
            Self::TestProcess { test, source } => {
                named(formatter, test)?;
                write!(formatter, " could not complete under its profile: {source}")
            }
        }
    }
}

fn unenforceable(formatter: &mut fmt::Formatter<'_>, ceiling: AddressSpaceCeiling) -> fmt::Result {
    write!(
        formatter,
        "a {ceiling} address-space ceiling is not enforceable on this platform"
    )
}

fn refused(
    formatter: &mut fmt::Formatter<'_>,
    ceiling: AddressSpaceCeiling,
    source: &io::Error,
) -> fmt::Result {
    write!(
        formatter,
        "the operating system refused a {ceiling} address-space ceiling: {source}"
    )
}

fn exceeded(
    formatter: &mut fmt::Formatter<'_>,
    test: &str,
    limit: fmt::Arguments<'_>,
) -> fmt::Result {
    named(formatter, test)?;
    write!(formatter, " exceeded its {limit}")
}

fn named(formatter: &mut fmt::Formatter<'_>, test: &str) -> fmt::Result {
    formatter.write_str("test `")?;
    escaped_controls(formatter, test)?;
    formatter.write_str("`")
}

/// Names the file to edit and the class rule, so the refusal is actionable.
fn drift(
    formatter: &mut fmt::Formatter<'_>,
    declaration: &str,
    missing: &[String],
    undeclared: &[String],
) -> fmt::Result {
    write!(
        formatter,
        "the declared test set disagrees with the test executable; edit {declaration} so it \
         names each test once, as small when the test only computes in memory and as medium \
         when it touches the filesystem, a child process or the repository"
    )?;
    for test in undeclared {
        formatter.write_str("\n  undeclared: ")?;
        escaped_controls(formatter, test)?;
    }
    for test in missing {
        formatter.write_str("\n  declared but absent: ")?;
        escaped_controls(formatter, test)?;
    }
    Ok(())
}

fn invalid_argument(
    formatter: &mut fmt::Formatter<'_>,
    argument: ProfileArgument,
    observed: Option<&str>,
) -> fmt::Result {
    let Some(observed) = observed else {
        return write!(formatter, "resource-profile {} is missing", argument.name());
    };
    write!(formatter, "resource-profile {} `", argument.name())?;
    escaped_controls(formatter, observed)?;
    write!(formatter, "` {}", argument.requirement())
}

/// Renders the failing test's own streams verbatim, because a meaningful
/// failure is a multi-line assertion report that escaping would destroy.
fn failed(
    formatter: &mut fmt::Formatter<'_>,
    test: &str,
    code: Option<i32>,
    stdout: &str,
    stderr: &str,
) -> fmt::Result {
    named(formatter, test)?;
    match code {
        Some(code) => write!(formatter, " failed with exit code {code}")?,
        None => formatter.write_str(" was terminated by a signal")?,
    }
    write!(
        formatter,
        "\n--- stdout ---\n{stdout}\n--- stderr ---\n{stderr}"
    )
}
