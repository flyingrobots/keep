//! This module owns typed resource-profile refusals.

mod display;

use std::error::Error;
use std::fmt;
use std::io;
use std::time::Duration;

use crate::bounded_process::ProcessError;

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
        declaration: &'static str,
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
    /// One captured stream of the profiled child exceeded its retained bound.
    OutputLimitExceeded {
        test: String,
        stream: &'static str,
        maximum: usize,
    },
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
    /// The profiled child could not be run to a classified outcome.
    TestProcess { test: String, source: ProcessError },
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
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Ceiling => "ceiling",
            Self::Deadline => "deadline",
            Self::Executable => "executable",
            Self::Extra => "extra argument",
            Self::Program => "program",
            Self::TestName => "test name",
        }
    }

    pub(super) const fn requirement(self) -> &'static str {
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

impl Error for ResourceProfileError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::CeilingRefused { source, .. } | Self::Runner { source, .. } => Some(source),
            Self::Process { source, .. } | Self::TestProcess { source, .. } => Some(source),
            Self::CeilingNotEnforceable { .. }
            | Self::DeadlineExceeded { .. }
            | Self::DeclaredSetDrift { .. }
            | Self::DuplicateDeclaration { .. }
            | Self::EmptyDeclaredSet
            | Self::EnvironmentUnavailable { .. }
            | Self::InvalidArgument { .. }
            | Self::MemoryCeilingExceeded { .. }
            | Self::NoTestExecuted { .. }
            | Self::OutputLimitExceeded { .. }
            | Self::TestFailed { .. } => None,
            Self::TestExecutable(refusal) => refusal.source(),
        }
    }
}
