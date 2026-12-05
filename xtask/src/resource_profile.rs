//! This module owns enforced resource-profile execution of declared tests.
//!
//! A profile launches each declared test as its own bounded child. The
//! deadline, owned scratch directory, cleared environment and Linux
//! address-space ceiling are enforced; `rationale.md` records why the
//! ceiling is applied by a stage process and which restrictions remain gaps.

mod address_space_ceiling;
mod declared_documentation_tests;
mod declared_set;
mod error;
mod launch;
mod profile_limits;
mod stage;
mod test_executable;

use std::env;
use std::ffi::OsString;
use std::io::Write;
use std::path::Path;
use std::time::Instant;

use error::ProfileArgument;
pub(crate) use error::ResourceProfileError;
use launch::{ProfiledTest, launch};
use profile_limits::ProfileLimits;

/// The hidden subcommand that launches one test under explicit limits.
pub(crate) const LAUNCH_COMMAND: &str = "__resource-profile-launch";
/// The hidden subcommand that stages one profiled child.
pub(crate) const STAGE_COMMAND: &str = stage::COMMAND;

/// Runs every declared documentation-policy test under its class limits.
///
/// Builds the `xtask` unit-test executable, refuses unless it lists exactly
/// the declared set, then launches each test in declared order and stops at
/// the first refusal. Each admitted test is reported with its class and
/// elapsed time; the final line reports the witness count.
///
/// # Errors
///
/// Returns the first typed limit, test failure or runner failure.
pub(crate) fn run_documentation_policy(
    repository_root: &Path,
    report: &mut impl Write,
) -> Result<(), ResourceProfileError> {
    let declared = declared_documentation_tests::declared()?;
    for test in declared.tests() {
        test.class().limits().ceiling().admit_platform()?;
    }
    let executable =
        test_executable::build(repository_root, &declared_documentation_tests::TARGET)?;
    let listed = test_executable::list(&executable)?;
    declared.reconcile(&listed, declared_documentation_tests::SCOPE)?;
    let working_directory = repository_root.join(declared_documentation_tests::TARGET.package);
    for test in declared.tests() {
        let started = Instant::now();
        let profiled = ProfiledTest {
            executable: &executable,
            name: test.name(),
            working_directory: &working_directory,
        };
        launch(&profiled, test.class().limits())?;
        writeln!(
            report,
            "admitted {} {} in {}ms",
            test.class().name(),
            test.name(),
            started.elapsed().as_millis()
        )
        .map_err(report_failure)?;
    }
    writeln!(
        report,
        "admitted {} documentation-policy tests under their resource profile",
        declared.tests().len()
    )
    .map_err(report_failure)
}

/// Launches `DEADLINE_MS CEILING EXECUTABLE TEST` in the current directory.
///
/// `CEILING` is a positive byte count or `undeclared`. Success is silent.
///
/// # Errors
///
/// Returns an argument refusal or the launch's typed outcome.
pub(crate) fn run_launch(
    mut arguments: impl Iterator<Item = OsString>,
) -> Result<(), ResourceProfileError> {
    let deadline = stage::unicode(ProfileArgument::Deadline, arguments.next())?;
    let ceiling = stage::unicode(ProfileArgument::Ceiling, arguments.next())?;
    let limits = ProfileLimits::parse(&deadline, &ceiling)?;
    let executable = arguments
        .next()
        .ok_or(ResourceProfileError::InvalidArgument {
            argument: ProfileArgument::Executable,
            observed: None,
        })?;
    let name = stage::unicode(ProfileArgument::TestName, arguments.next())?;
    if let Some(extra) = arguments.next() {
        return Err(ResourceProfileError::InvalidArgument {
            argument: ProfileArgument::Extra,
            observed: Some(extra.to_string_lossy().into_owned()),
        });
    }
    let working_directory = env::current_dir().map_err(|source| ResourceProfileError::Runner {
        action: "resolve the launch directory",
        source,
    })?;
    let profiled = ProfiledTest {
        executable: Path::new(&executable),
        name: &name,
        working_directory: &working_directory,
    };
    launch(&profiled, limits)
}

/// Runs the stage process; see [`stage`].
///
/// # Errors
///
/// Returns only when the stage refuses: a successful stage never returns.
pub(crate) fn run_stage(
    arguments: impl Iterator<Item = OsString>,
) -> Result<(), ResourceProfileError> {
    match stage::run(arguments)? {}
}

const fn report_failure(source: std::io::Error) -> ResourceProfileError {
    ResourceProfileError::Runner {
        action: "write the profile report",
        source,
    }
}
