//! This module owns the stage process that becomes one profiled test.
//!
//! The launcher cannot run code between `fork` and `exec` without `unsafe`,
//! so it starts this stage instead. The stage is a fresh process holding
//! nothing of the test: it lowers its own limits and then replaces itself
//! with the test executable, which therefore never runs unlimited.

use std::convert::Infallible;
use std::ffi::OsString;
use std::os::unix::process::CommandExt;
use std::process::Command;

use super::address_space_ceiling::MemoryCeiling;
use super::error::{ProfileArgument, ResourceProfileError};

/// The hidden subcommand that selects this stage.
pub(super) const COMMAND: &str = "__resource-profile-stage";

/// Applies the ceiling to this process and replaces it with `PROGRAM ARGS`.
///
/// This function returns only on refusal: a successful `exec` never returns.
pub(super) fn run(
    mut arguments: impl Iterator<Item = OsString>,
) -> Result<Infallible, ResourceProfileError> {
    let ceiling = MemoryCeiling::parse(&unicode(ProfileArgument::Ceiling, arguments.next())?)?;
    let program = arguments
        .next()
        .ok_or(ResourceProfileError::InvalidArgument {
            argument: ProfileArgument::Program,
            observed: None,
        })?;
    ceiling.apply_to_current_process()?;
    let source = Command::new(program).args(arguments).exec();
    Err(ResourceProfileError::Runner {
        action: "replace the stage with the test executable",
        source,
    })
}

pub(super) fn unicode(
    argument: ProfileArgument,
    value: Option<OsString>,
) -> Result<String, ResourceProfileError> {
    value
        .ok_or(ResourceProfileError::InvalidArgument {
            argument,
            observed: None,
        })?
        .into_string()
        .map_err(|invalid| ResourceProfileError::InvalidArgument {
            argument,
            observed: Some(invalid.to_string_lossy().into_owned()),
        })
}
