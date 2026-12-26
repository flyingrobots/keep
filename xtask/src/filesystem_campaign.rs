//! This module owns provisioning a disposable filesystem of a named kind and
//! running one test campaign on it.
//!
//! Mounting is the privileged step and goes through `sudo -n`. The campaign
//! runs as the calling user, who may not be root. Before it starts, the mount
//! under every scratch root is observed and compared with the request. When it
//! has ended, each root must still be the admitted directory on the admitted
//! mount, and the root it had to use must have been used. The image, the mount
//! and their directory are released whether or not the campaign succeeded.

mod campaign_placement;
mod campaign_request;
mod error;
mod filesystem_kind;
mod held_directory;
mod image_workspace;
pub(crate) mod mount_observation;
mod mount_table_watch;
mod provisioned_filesystem;
mod scratch_roots;
mod system_tool;

use std::ffi::{OsStr, OsString};
use std::io::{self, Write};
use std::path::Path;
use std::process::Command;

use campaign_placement::CampaignPlacement;
use campaign_request::{CampaignCommand, CampaignRequest, Requirement};
pub(crate) use error::FilesystemCampaignError;
use error::{FilesystemCampaignError as Error, Unavailability};
use filesystem_kind::FilesystemKind;
use image_workspace::ImageWorkspace;
use mount_observation::MountObservation;
use provisioned_filesystem::IMAGE_BYTES;
use scratch_roots::ScratchRoots;
use system_tool::TOOL_DEADLINE;

use crate::bounded_process::{self, TerminationDeferral};

const LOOP_CONTROL: &str = "/dev/loop-control";

/// Runs `KIND [--required] [--uses ROOT] [-- COMMAND [ARGUMENT]...]`.
///
/// # Errors
///
/// Returns the first typed failure, with a cleanup failure added to it. A kind
/// this machine cannot provide is an error only with `--required`; otherwise
/// it is reported as skipped.
pub(crate) fn run(
    arguments: impl Iterator<Item = OsString>,
    report: &mut impl Write,
) -> Result<(), Error> {
    run_in(&std::env::temp_dir(), arguments, report)
}

/// Runs one campaign whose workspace is made below `parent`.
fn run_in(
    parent: &Path,
    arguments: impl Iterator<Item = OsString>,
    report: &mut impl Write,
) -> Result<(), Error> {
    let request = CampaignRequest::parse(arguments)?;
    let outcome = provision(&request, parent, report);
    settle(&request, outcome, report)
}

/// Turns an unavailable kind into a reported skip unless it was required.
fn settle(
    request: &CampaignRequest,
    outcome: Result<(), Error>,
    report: &mut impl Write,
) -> Result<(), Error> {
    match (request.requirement, outcome) {
        (Requirement::Optional, Err(Error::Unavailable(reason))) => {
            let kind = request.kind.identifier();
            writeln!(report, "SKIPPED {kind}: {reason}; nothing was tested").map_err(report_failure)
        }
        (_, outcome) => outcome,
    }
}

fn provision(
    request: &CampaignRequest,
    parent: &Path,
    report: &mut impl Write,
) -> Result<(), Error> {
    admit_host()?;
    let deferral = TerminationDeferral::begin("filesystem campaign")?;
    let workspace = ImageWorkspace::create_in(parent)
        .map_err(|source| Error::io("create the filesystem workspace", source))?;
    let outcome = provisioned_filesystem::report_other_workspaces(&workspace, report)
        .and_then(|()| on_provisioned(request, &workspace, &deferral, report));
    let released =
        provisioned_filesystem::release(&workspace, report).map_err(|source| Error::LeftBehind {
            path: workspace.root().to_owned(),
            source: Box::new(source),
        });
    let interrupted = deferral.admit().map_err(Error::from);
    with_cleanup(with_interruption(outcome, interrupted), released)
}

/// An interruption wins: an unavailable kind would turn it into a skip.
fn with_interruption(
    outcome: Result<(), Error>,
    interrupted: Result<(), Error>,
) -> Result<(), Error> {
    interrupted.and(outcome)
}

fn with_cleanup(outcome: Result<(), Error>, released: Result<(), Error>) -> Result<(), Error> {
    match (outcome, released) {
        (Err(primary), Err(additional)) => Err(Error::Additional {
            primary: Box::new(primary),
            additional: Box::new(additional),
        }),
        (outcome, released) => outcome.and(released),
    }
}

/// Refuses a host that cannot mount an image for an ordinary user.
fn admit_host() -> Result<(), Error> {
    if !cfg!(target_os = "linux") {
        return Err(Error::Unavailable(Unavailability::NotLinux));
    }
    if rustix::process::geteuid().is_root() {
        return Err(Error::Unavailable(Unavailability::CallerIsRoot));
    }
    if !Path::new(LOOP_CONTROL).exists() {
        return Err(Error::Unavailable(Unavailability::NoLoopDevices));
    }
    system_tool::check_privileged("true", [OsStr::new("--")], TOOL_DEADLINE).map_err(|error| {
        match error {
            Error::ToolFailed { diagnostic, .. } => {
                Error::Unavailable(Unavailability::NoPrivilege(diagnostic))
            }
            error => error,
        }
    })
}

fn on_provisioned(
    request: &CampaignRequest,
    workspace: &ImageWorkspace,
    deferral: &TerminationDeferral,
    report: &mut impl Write,
) -> Result<(), Error> {
    let kind = request.kind;
    provisioned_filesystem::make(kind, workspace)?;
    provisioned_filesystem::mount(kind, workspace)?;
    let roots = ScratchRoots::on(&workspace.image(), &workspace.mount_point());
    provisioned_filesystem::create_owned(&roots)?;
    let program = kind.make_program();
    let made = kind.identifier();
    writeln!(report, "made {made} with {program} in {IMAGE_BYTES} bytes")
        .map_err(report_failure)?;
    // The placement holds descriptors on the filesystem. It is dropped here,
    // before the caller unmounts it.
    let placement = CampaignPlacement::observe(workspace, &roots)?;
    let start = || {
        deferral.admit()?;
        let Some(command) = &request.command else {
            return Ok(());
        };
        placement.mark_unused()?;
        start_campaign(command, &roots, kind, placement.mounts())
    };
    admit_then_start(kind, &roots, placement.mounts(), start, report)?;
    if request.command.is_some() {
        placement.require_unmoved(workspace, &roots, report)?;
        placement.require_use(&roots, request.required_root, report)?;
    }
    Ok(())
}

/// Compares the mount under every scratch root with the request, then starts
/// the campaign.
///
/// `start` is called only when every root is where the request says. This is
/// the PLACE control: a campaign on the wrong filesystem fails before its
/// first case.
fn admit_then_start(
    kind: FilesystemKind,
    roots: &ScratchRoots,
    mounts: &[MountObservation; 2],
    start: impl FnOnce() -> Result<(), Error>,
    report: &mut impl Write,
) -> Result<(), Error> {
    for (root, observed) in roots.roots().iter().zip(mounts) {
        writeln!(report, "observed {}: {observed}", root.variable).map_err(report_failure)?;
        roots.admit(kind, root, observed)?;
    }
    start()
}

fn start_campaign(
    command: &CampaignCommand,
    roots: &ScratchRoots,
    kind: FilesystemKind,
    mounts: &[MountObservation; 2],
) -> Result<(), Error> {
    let mut process = Command::new(&command.program);
    process.args(&command.arguments);
    let [_, temporary] = mounts;
    process.env(
        "KEEP_CAMPAIGN_PLACEMENT",
        format!(
            "{}:{}:{}:{}",
            kind.identifier(),
            kind.make_program(),
            temporary.id,
            IMAGE_BYTES
        ),
    );
    for root in roots.roots() {
        process.env(root.variable, &root.path);
    }
    let output = bounded_process::status_ending_group("campaign", &mut process)?;
    if output.succeeded {
        Ok(())
    } else {
        Err(Error::CampaignFailed { code: output.code })
    }
}

const fn report_failure(source: io::Error) -> Error {
    Error::io("write the campaign report", source)
}

#[cfg(test)]
#[path = "filesystem_campaign/tests.rs"]
mod tests;

#[cfg(all(test, target_os = "linux"))]
#[path = "filesystem_campaign/real_mount_tests.rs"]
mod real_mount_tests;
