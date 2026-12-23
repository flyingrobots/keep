//! This module owns provisioning a disposable filesystem of a named kind and
//! running one test campaign on it.
//!
//! Mounting is the privileged step and goes through `sudo -n`. The campaign
//! runs as the calling user, who may not be root. Before it starts, the mount
//! under every scratch root is observed and compared with the request; after
//! it, at least one scratch root must have been used. The image, the mount
//! and their directory are released whether or not the campaign succeeded.

mod campaign_request;
mod error;
mod filesystem_kind;
mod image_workspace;
mod mount_observation;
mod scratch_roots;
mod system_tool;

use std::ffi::{OsStr, OsString};
use std::io::{self, Write};
use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use campaign_request::{CampaignCommand, CampaignRequest, Requirement};
pub(crate) use error::FilesystemCampaignError;
use error::{FilesystemCampaignError as Error, Unavailability};
use filesystem_kind::FilesystemKind;
use image_workspace::ImageWorkspace;
use mount_observation::MountObservation;
use scratch_roots::ScratchRoots;

use crate::bounded_process::{self, TerminationDeferral};

/// Room for the crash matrix and the test suites, not for build output.
const IMAGE_BYTES: u64 = 1_073_741_824;
const LOOP_CONTROL: &str = "/dev/loop-control";
const REGISTERED_DRIVERS: &str = "/proc/filesystems";
/// How long a busy unmount is asked again, for a descendant that is exiting.
const UNMOUNT_WAIT: Duration = Duration::from_secs(10);
const UNMOUNT_INTERVAL: Duration = Duration::from_millis(100);

/// Runs `KIND [--required] [-- COMMAND [ARGUMENT]...]`.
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
    let request = CampaignRequest::parse(arguments)?;
    let outcome = provision(&request, report);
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

fn provision(request: &CampaignRequest, report: &mut impl Write) -> Result<(), Error> {
    admit_host()?;
    let deferral = TerminationDeferral::begin("filesystem campaign")?;
    let workspace = ImageWorkspace::create_in(&std::env::temp_dir())
        .map_err(|source| Error::io("create the filesystem workspace", source))?;
    let outcome = on_provisioned(request, &workspace, &deferral, report);
    let released = release(&workspace, report).map_err(|source| Error::LeftBehind {
        path: workspace.root().to_owned(),
        source: Box::new(source),
    });
    let interrupted = deferral.admit().map_err(Error::from);
    with_cleanup(outcome.and(interrupted), released)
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
    match system_tool::run_privileged("true", [OsStr::new("--")]) {
        Err(Error::ToolFailed { .. }) => Err(Error::Unavailable(Unavailability::NoPrivilege)),
        result => result,
    }
}

fn on_provisioned(
    request: &CampaignRequest,
    workspace: &ImageWorkspace,
    deferral: &TerminationDeferral,
    report: &mut impl Write,
) -> Result<(), Error> {
    let kind = request.kind;
    workspace
        .populate(IMAGE_BYTES)
        .map_err(|source| Error::io("reserve the filesystem image", source))?;
    let image = workspace.image();
    let options = [&["-q"], kind.keep_reservation()].concat();
    let arguments = options
        .into_iter()
        .map(OsStr::new)
        .chain([image.as_os_str()]);
    system_tool::run(kind.make_program(), arguments)?;
    workspace
        .require_reserved(IMAGE_BYTES)
        .map_err(|source| Error::io("keep the filesystem image reserved", source))?;
    mount(kind, workspace)?;
    let roots = ScratchRoots::on(&workspace.mount_point());
    create_owned(&roots)?;
    let program = kind.make_program();
    writeln!(
        report,
        "made {} with {program} in {IMAGE_BYTES} bytes",
        kind.identifier()
    )
    .map_err(report_failure)?;
    let start = || {
        deferral.admit()?;
        request
            .command
            .as_ref()
            .map_or(Ok(()), |command| start_campaign(command, &roots))
    };
    admit_then_start(kind, &roots, MountObservation::of_directory, start, report)?;
    if request.command.is_some() {
        require_use(&roots, report)?;
    }
    Ok(())
}

/// Mounts the image with the driver of its own kind.
fn mount(kind: FilesystemKind, workspace: &ImageWorkspace) -> Result<(), Error> {
    let mounted = system_tool::run_privileged(
        "mount",
        [
            OsStr::new("-t"),
            OsStr::new(kind.identifier()),
            OsStr::new("-o"),
            OsStr::new("loop,nodev,nosuid"),
            workspace.image().as_os_str(),
            workspace.mount_point().as_os_str(),
        ],
    );
    // Mounting asks the kernel to load the driver, so its absence is known
    // only after a refusal.
    if mounted.is_err() {
        let drivers = std::fs::read_to_string(REGISTERED_DRIVERS)
            .map_err(|source| Error::io("read the registered filesystem drivers", source))?;
        if !kind.is_registered(&drivers) {
            return Err(Error::Unavailable(Unavailability::MissingDriver));
        }
    }
    mounted
}

/// Creates the scratch roots on the new filesystem for the calling user.
fn create_owned(roots: &ScratchRoots) -> Result<(), Error> {
    let owner = rustix::process::geteuid().as_raw().to_string();
    let group = rustix::process::getegid().as_raw().to_string();
    let options = ["-d", "-m", "0700", "-o", &owner, "-g", &group].map(OsStr::new);
    let directories = roots.roots().iter().map(|root| root.path.as_os_str());
    system_tool::run_privileged("install", options.into_iter().chain(directories))
}

/// Observes the mount under every scratch root, then starts the campaign.
///
/// `start` is called only when every root is where the request says. This is
/// the PLACE control: a campaign on the wrong filesystem fails before its
/// first case.
fn admit_then_start(
    kind: FilesystemKind,
    roots: &ScratchRoots,
    observe: impl Fn(&Path) -> io::Result<MountObservation>,
    start: impl FnOnce() -> Result<(), Error>,
    report: &mut impl Write,
) -> Result<(), Error> {
    for root in roots.roots() {
        let observed = observe(&root.path)
            .map_err(|source| Error::io("observe the mount under a scratch root", source))?;
        writeln!(report, "observed {}: {observed}", root.variable).map_err(report_failure)?;
        roots.admit(kind, root, &observed)?;
    }
    start()
}

fn start_campaign(command: &CampaignCommand, roots: &ScratchRoots) -> Result<(), Error> {
    roots
        .mark_unused()
        .map_err(|source| Error::io("mark the scratch roots unused", source))?;
    let mut process = Command::new(&command.program);
    process.args(&command.arguments);
    for root in roots.roots() {
        process.env(root.variable, &root.path);
    }
    let output = bounded_process::status("campaign", &mut process, None)?;
    if output.succeeded {
        Ok(())
    } else {
        Err(Error::CampaignFailed { code: output.code })
    }
}

/// Reports which scratch roots the campaign used and refuses when none was.
fn require_use(roots: &ScratchRoots, report: &mut impl Write) -> Result<(), Error> {
    let mut any_used = false;
    for root in roots.roots() {
        let used = root
            .was_used()
            .map_err(|source| Error::io("observe the use of a scratch root", source))?;
        any_used |= used;
        let state = if used { "used" } else { "not used" };
        writeln!(report, "{} was {state}", root.variable).map_err(report_failure)?;
    }
    if any_used {
        Ok(())
    } else {
        Err(Error::UnusedScratchRoots)
    }
}

/// Unmounts what is mounted at the owned mount point, then removes the three
/// entries this command made. The mount table decides, so a mount whose tool
/// was interrupted is released too.
fn release(workspace: &ImageWorkspace, report: &mut impl Write) -> Result<(), Error> {
    let mount_point = workspace.mount_point();
    let is_mounted = || {
        MountObservation::exists_at(&mount_point)
            .map_err(|source| Error::io("read the mount table", source))
    };
    let started = Instant::now();
    while is_mounted()? {
        let unmounted = system_tool::run_privileged("umount", [mount_point.as_os_str()]);
        if unmounted.is_err() && started.elapsed() >= UNMOUNT_WAIT {
            return unmounted;
        }
        if unmounted.is_err() {
            thread::sleep(UNMOUNT_INTERVAL);
        }
    }
    workspace
        .remove()
        .map_err(|source| Error::io("remove the filesystem workspace", source))?;
    writeln!(report, "released {}", workspace.root().display()).map_err(report_failure)
}

const fn report_failure(source: io::Error) -> Error {
    Error::io("write the campaign report", source)
}

#[cfg(test)]
#[path = "filesystem_campaign/tests.rs"]
mod tests;
