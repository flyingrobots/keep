//! This module owns typed resource-profile refusals and their diagnostics.

use std::error::Error;
use std::fmt;
use std::io;
use std::time::Duration;

use crate::bounded_process::ProcessError;
use crate::diagnostic::escaped_controls;

use super::address_space_ceiling::AddressSpaceCeiling;
use super::test_executable::TestExecutableRefusal;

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
        argument: ProfileArgument,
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
    /// The test executable could not be built, identified or listed.
    TestExecutable(TestExecutableRefusal),
    /// The profiled test ran and failed; its own output is retained.
    TestFailed {
        test: String,
        code: Option<i32>,
        stdout: String,
        stderr: String,
    },
}

/// One argument of the hidden launcher and stage subcommands.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ProfileArgument {
    /// The address-space ceiling in bytes, or `undeclared`.
    Ceiling,
    /// The per-test deadline in milliseconds.
    Deadline,
    /// The libtest executable that contains the test.
    Executable,
    /// An argument beyond the admitted form.
    Extra,
    /// The program the stage becomes.
    Program,
    /// The exact libtest name.
    TestName,
}

impl ProfileArgument {
    const fn name(self) -> &'static str {
        match self {
            Self::Ceiling => "ceiling",
            Self::Deadline => "deadline",
            Self::Executable => "executable",
            Self::Extra => "extra argument",
            Self::Program => "program",
            Self::TestName => "test name",
        }
    }

    const fn requirement(self) -> &'static str {
        match self {
            Self::Ceiling => "is neither a positive byte count nor `undeclared`",
            Self::Deadline => "is not a positive millisecond count",
            Self::Extra => "is not admitted",
            Self::Executable | Self::Program | Self::TestName => "is not valid Unicode",
        }
    }
}

impl fmt::Debug for ResourceProfileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, formatter)
    }
}

impl fmt::Display for ResourceProfileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CeilingNotEnforceable { ceiling } => write!(
                formatter,
                "a {ceiling} address-space ceiling is not enforceable on this platform"
            ),
            Self::CeilingRefused { ceiling, source } => write!(
                formatter,
                "the operating system refused a {ceiling} address-space ceiling: {source}"
            ),
            Self::DeadlineExceeded { test, deadline } => {
                exceeded(formatter, test, format_args!("{deadline:?} deadline"))
            }
            Self::MemoryCeilingExceeded { test, ceiling } => exceeded(
                formatter,
                test,
                format_args!("{ceiling} address-space ceiling"),
            ),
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
        }
    }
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
            | Self::TestFailed { .. } => None,
            Self::TestExecutable(refusal) => refusal.source(),
        }
    }
}
