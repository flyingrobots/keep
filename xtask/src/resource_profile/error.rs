//! This module owns typed resource-profile refusals and their diagnostics.

use std::error::Error;
use std::fmt;
use std::io;
use std::time::Duration;

use crate::bounded_process::ProcessError;
use crate::diagnostic::escaped_controls;

use super::address_space_ceiling::AddressSpaceCeiling;

/// A typed refusal from declaring, staging or launching a profiled test.
pub(crate) enum ResourceProfileError {
    /// The platform cannot lower the address-space limit to the declared ceiling.
    CeilingNotEnforceable { ceiling: AddressSpaceCeiling },
    /// The operating system refused the declared ceiling in the stage process.
    CeilingRefused {
        ceiling: AddressSpaceCeiling,
        source: io::Error,
    },
    /// The profiled child outlived its declared deadline and was terminated.
    DeadlineExceeded { test: String, deadline: Duration },
    /// The declared set and the tests the executable lists disagree.
    DeclaredSetDrift {
        missing: Vec<String>,
        undeclared: Vec<String>,
    },
    /// One test was declared more than once, so its class is ambiguous.
    DuplicateDeclaration { test: String },
    /// A profile was asked to run no tests at all.
    EmptyDeclaredSet,
    /// A variable the reviewed child environment requires is unavailable.
    EnvironmentUnavailable { variable: &'static str },
    /// A launcher or stage argument is absent or outside its admitted form.
    InvalidArgument {
        argument: &'static str,
        observed: Option<String>,
    },
    /// The profiled child died on an allocation its declared ceiling refused.
    MemoryCeilingExceeded {
        test: String,
        ceiling: AddressSpaceCeiling,
    },
    /// The child succeeded without reporting that the named test ran.
    NoTestExecuted { test: String },
    /// Bounded child execution failed outside a declared limit.
    Process {
        action: &'static str,
        source: ProcessError,
    },
    /// Owned scratch state or the runner's own streams failed.
    Runner {
        action: &'static str,
        source: io::Error,
    },
    /// The test executable could not be built or identified exactly once.
    TestExecutable { reason: String },
    /// The profiled test ran and failed; its own output is retained.
    TestFailed {
        test: String,
        code: Option<i32>,
        stdout: String,
        stderr: String,
    },
}

impl fmt::Debug for ResourceProfileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, formatter)
    }
}

impl fmt::Display for ResourceProfileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CeilingNotEnforceable { .. }
            | Self::CeilingRefused { .. }
            | Self::DeadlineExceeded { .. }
            | Self::MemoryCeilingExceeded { .. } => limit(formatter, self),
            Self::DeclaredSetDrift {
                missing,
                undeclared,
            } => drift(formatter, missing, undeclared),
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
                invalid_argument(formatter, argument, observed.as_deref())
            }
            Self::NoTestExecuted { test } => {
                named(formatter, test)?;
                formatter.write_str(" did not execute under its resource profile")
            }
            Self::Process { action, source } => write!(formatter, "cannot {action}: {source}"),
            Self::Runner { action, source } => write!(formatter, "cannot {action}: {source}"),
            Self::TestExecutable { reason } => {
                formatter.write_str("cannot identify the profiled test executable: ")?;
                escaped_controls(formatter, reason)
            }
            Self::TestFailed {
                test,
                code,
                stdout,
                stderr,
            } => failed(formatter, test, *code, stdout, stderr),
        }
    }
}

fn limit(formatter: &mut fmt::Formatter<'_>, error: &ResourceProfileError) -> fmt::Result {
    match error {
        ResourceProfileError::CeilingNotEnforceable { ceiling } => write!(
            formatter,
            "a {ceiling} address-space ceiling is not enforceable on this platform"
        ),
        ResourceProfileError::CeilingRefused { ceiling, source } => write!(
            formatter,
            "the operating system refused a {ceiling} address-space ceiling: {source}"
        ),
        ResourceProfileError::DeadlineExceeded { test, deadline } => {
            named(formatter, test)?;
            write!(formatter, " exceeded its {deadline:?} deadline")
        }
        ResourceProfileError::MemoryCeilingExceeded { test, ceiling } => {
            named(formatter, test)?;
            write!(formatter, " exceeded its {ceiling} address-space ceiling")
        }
        _ => Ok(()),
    }
}

fn named(formatter: &mut fmt::Formatter<'_>, test: &str) -> fmt::Result {
    formatter.write_str("test `")?;
    escaped_controls(formatter, test)?;
    formatter.write_str("`")
}

fn drift(
    formatter: &mut fmt::Formatter<'_>,
    missing: &[String],
    undeclared: &[String],
) -> fmt::Result {
    formatter.write_str("the declared test set disagrees with the test executable")?;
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
    argument: &str,
    observed: Option<&str>,
) -> fmt::Result {
    let Some(observed) = observed else {
        return write!(formatter, "resource-profile {argument} is missing");
    };
    write!(formatter, "resource-profile {argument} `")?;
    escaped_controls(formatter, observed)?;
    formatter.write_str(match argument {
        "deadline" => "` is not a positive millisecond count",
        "ceiling" => "` is neither a positive byte count nor `undeclared`",
        "extra argument" => "` is not admitted",
        _ => "` is not valid Unicode",
    })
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

impl Error for ResourceProfileError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::CeilingRefused { source, .. } | Self::Runner { source, .. } => Some(source),
            Self::Process { source, .. } => Some(source),
            Self::CeilingNotEnforceable { .. }
            | Self::DeadlineExceeded { .. }
            | Self::DeclaredSetDrift { .. }
            | Self::DuplicateDeclaration { .. }
            | Self::EmptyDeclaredSet
            | Self::EnvironmentUnavailable { .. }
            | Self::InvalidArgument { .. }
            | Self::MemoryCeilingExceeded { .. }
            | Self::NoTestExecuted { .. }
            | Self::TestExecutable { .. }
            | Self::TestFailed { .. } => None,
        }
    }
}
