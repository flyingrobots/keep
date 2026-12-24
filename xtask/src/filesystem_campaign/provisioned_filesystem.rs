//! This module owns making, mounting and releasing one image filesystem.

use std::ffi::OsStr;
use std::fmt;
use std::io::{self, Write};
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use super::error::{FilesystemCampaignError as Error, Unavailability};
use super::filesystem_kind::FilesystemKind;
use super::image_workspace::ImageWorkspace;
use super::mount_observation::MountObservation;
use super::scratch_roots::ScratchRoots;
use super::{report_failure, system_tool};
use crate::diagnostic::escaped_path;

/// Room for the crash matrix and the test suites, not for build output.
pub(super) const IMAGE_BYTES: u64 = 1_073_741_824;
const REGISTERED_DRIVERS: &str = "/proc/filesystems";
/// How long a busy unmount is asked again, for a descendant that is exiting.
const UNMOUNT_WAIT: Duration = Duration::from_secs(10);
const UNMOUNT_INTERVAL: Duration = Duration::from_millis(100);

/// A path in the report, with its control characters escaped.
struct EscapedPath<'a>(&'a Path);

impl fmt::Display for EscapedPath<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        escaped_path(formatter, self.0)
    }
}

/// Makes the filesystem in an image whose space stays reserved.
pub(super) fn make(kind: FilesystemKind, workspace: &ImageWorkspace) -> Result<(), Error> {
    workspace
        .populate(IMAGE_BYTES)
        .map_err(|source| Error::io("reserve the filesystem image", source))?;
    let image = workspace.image();
    let options = [&["-q"], kind.features(), kind.keep_reservation()].concat();
    let arguments = options
        .into_iter()
        .map(OsStr::new)
        .chain([image.as_os_str()]);
    system_tool::run(kind.make_program(), arguments)?;
    workspace
        .restore_reservation(IMAGE_BYTES)
        .map_err(|source| Error::io("keep the filesystem image reserved", source))
}

/// Mounts the image with the driver its kind names.
pub(super) fn mount(kind: FilesystemKind, workspace: &ImageWorkspace) -> Result<(), Error> {
    let mounted = system_tool::run_privileged(
        "mount",
        [
            OsStr::new("-t"),
            OsStr::new(kind.driver()),
            OsStr::new("-o"),
            OsStr::new("loop,nodev,nosuid"),
            workspace.image().as_os_str(),
            workspace.mount_point().as_os_str(),
        ],
    );
    mounted.map_err(|error| {
        refused_mount(kind, &workspace.mount_point(), error, || {
            std::fs::read_to_string(REGISTERED_DRIVERS)
        })
    })
}

/// Tells a missing driver from another failure to mount.
///
/// Mounting asks the kernel to load the driver, so its absence is known only
/// after a refusal. An unregistered driver alone does not show it: a mount that
/// fails earlier, without a free loop device for example, never asks for the
/// driver. `mount` therefore has to say so too.
pub(super) fn refused_mount(
    kind: FilesystemKind,
    mount_point: &Path,
    error: Error,
    drivers: impl FnOnce() -> io::Result<String>,
) -> Error {
    // What `mount` of util-linux prints in the C locale. Another wording stays
    // a failure of the tool, which is never a skip.
    let refusal = format!(
        "mount: {}: unknown filesystem type '{}'.",
        mount_point.display(),
        kind.driver()
    );
    let unknown_type = matches!(
        &error,
        Error::ToolFailed { diagnostic, .. } if diagnostic.lines().any(|line| line == refusal)
    );
    if !unknown_type {
        return error;
    }
    match drivers() {
        Ok(drivers) if kind.is_registered(&drivers) => error,
        Ok(_) => Error::Unavailable(Unavailability::MissingDriver),
        Err(source) => Error::io("read the registered filesystem drivers", source),
    }
}

/// Creates the scratch roots on the new filesystem for the calling user.
pub(super) fn create_owned(roots: &ScratchRoots) -> Result<(), Error> {
    let owner = rustix::process::geteuid().as_raw().to_string();
    let group = rustix::process::getegid().as_raw().to_string();
    let options = ["-d", "-m", "0700", "-o", &owner, "-g", &group].map(OsStr::new);
    let directories = roots.roots().iter().map(|root| root.path.as_os_str());
    system_tool::run_privileged("install", options.into_iter().chain(directories))
}

/// The mount this command made, or `None` when it is not mounted.
///
/// It is recognized by its image, so a mount whose tool was interrupted is
/// recognized too. Any other mount at or below the mount point is refused.
pub(super) fn own_mount(workspace: &ImageWorkspace) -> Result<Option<MountObservation>, Error> {
    let mounts = MountObservation::at_or_below(&workspace.mount_point())
        .map_err(|source| Error::io("read the mount table", source))?;
    sole_own_mount(mounts, workspace)
}

/// Takes the only mount when it is the image at the mount point.
pub(super) fn sole_own_mount(
    mounts: Vec<MountObservation>,
    workspace: &ImageWorkspace,
) -> Result<Option<MountObservation>, Error> {
    let mut own = None;
    for mount in mounts {
        if own.is_some() || !mount.is_image_at(&workspace.image(), &workspace.mount_point()) {
            return Err(Error::ForeignMount(Box::new(mount)));
        }
        own = Some(mount);
    }
    Ok(own)
}

/// Unmounts the own mount, then removes the three entries this command made.
///
/// Nothing is unmounted or removed while a mount this command did not make is
/// at or below the mount point.
pub(super) fn release(workspace: &ImageWorkspace, report: &mut impl Write) -> Result<(), Error> {
    let mount_point = workspace.mount_point();
    let started = Instant::now();
    while own_mount(workspace)?.is_some() {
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
    writeln!(report, "released {}", EscapedPath(workspace.root())).map_err(report_failure)
}

/// Names other workspaces beside this one, which are never touched.
pub(super) fn report_other_workspaces(
    workspace: &ImageWorkspace,
    report: &mut impl Write,
) -> Result<(), Error> {
    let others = workspace
        .others()
        .map_err(|source| Error::io("list other filesystem workspaces", source))?;
    others.iter().try_for_each(|path| {
        writeln!(
            report,
            "not touched: {}, which another campaign uses or left behind",
            EscapedPath(path)
        )
        .map_err(report_failure)
    })
}
