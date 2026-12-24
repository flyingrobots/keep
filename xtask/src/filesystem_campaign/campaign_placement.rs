//! This module owns what was observed under the scratch roots before a
//! campaign, and the comparison with it afterwards.

use std::io::Write;

use super::error::FilesystemCampaignError as Error;
use super::held_directory::HeldDirectory;
use super::image_workspace::ImageWorkspace;
use super::mount_observation::MountObservation;
use super::mount_table_watch::MountTableWatch;
use super::scratch_roots::{ScratchRoot, ScratchRoots};
use super::{provisioned_filesystem, report_failure};

/// The opened scratch roots and the mount each is on.
pub(super) struct CampaignPlacement {
    held: [HeldDirectory; 2],
    mounts: [MountObservation; 2],
    watch: MountTableWatch,
}

impl CampaignPlacement {
    /// Opens every root and observes the mount under it.
    ///
    /// Refuses a mount this command did not make at or below its mount point.
    pub(super) fn observe(workspace: &ImageWorkspace, roots: &ScratchRoots) -> Result<Self, Error> {
        let watch = MountTableWatch::start()
            .map_err(|source| Error::io("watch the mount table", source))?;
        let held = roots
            .open()
            .map_err(|source| Error::io("open the scratch roots", source))?;
        let [tests, crashes] = &held;
        let mounts = [observe_mount(tests)?, observe_mount(crashes)?];
        provisioned_filesystem::own_mount(workspace)?;
        Ok(Self {
            held,
            mounts,
            watch,
        })
    }

    /// The mount under every root, in the order of the roots.
    pub(super) const fn mounts(&self) -> &[MountObservation; 2] {
        &self.mounts
    }

    /// Marks every root, so that a later entry in it shows.
    pub(super) fn mark_unused(&self) -> Result<(), Error> {
        self.held
            .iter()
            .try_for_each(HeldDirectory::mark_unused)
            .map_err(|source| Error::io("mark the scratch roots unused", source))
    }

    /// Refuses unless every root still leads to the admitted directory on the
    /// admitted mount, with no foreign mount at or below the mount point.
    ///
    /// A mount that came and went leaves no such trace. The report says
    /// whether the mount table changed at all.
    pub(super) fn require_unmoved(
        &self,
        workspace: &ImageWorkspace,
        roots: &ScratchRoots,
        report: &mut impl Write,
    ) -> Result<(), Error> {
        let changed = self
            .watch
            .has_changed()
            .map_err(|source| Error::io("ask whether the mount table changed", source))?;
        let state = if changed { "changed" } else { "did not change" };
        writeln!(report, "the mount table {state} during the campaign").map_err(report_failure)?;
        provisioned_filesystem::own_mount(workspace)?;
        for (root, (held, mount)) in self.admitted(roots) {
            let now = HeldDirectory::open(&root.path)
                .map_err(|source| Error::io("open a scratch root after the campaign", source))?;
            let now_mount = observe_mount(&now)?;
            let admitted = format!("mount-id={} {held}", mount.id);
            if !now.is_same_as(held) || now_mount.id != mount.id {
                return Err(Error::MovedScratchRoot {
                    variable: root.variable,
                    admitted,
                    observed: format!("mount-id={} {now}", now_mount.id),
                });
            }
            writeln!(report, "{} is still {admitted}", root.variable).map_err(report_failure)?;
        }
        Ok(())
    }

    /// Reports which admitted directories were used and refuses unless the
    /// `required` one was, or any one when none is required.
    pub(super) fn require_use(
        &self,
        roots: &ScratchRoots,
        required: Option<&'static str>,
        report: &mut impl Write,
    ) -> Result<(), Error> {
        require_use(&self.held, roots, required, report)
    }

    fn admitted<'a>(
        &'a self,
        roots: &'a ScratchRoots,
    ) -> impl Iterator<Item = (&'a ScratchRoot, (&'a HeldDirectory, &'a MountObservation))> {
        roots.roots().iter().zip(self.held.iter().zip(&self.mounts))
    }
}

/// Decides use from the opened directories alone.
pub(super) fn require_use(
    held: &[HeldDirectory; 2],
    roots: &ScratchRoots,
    required: Option<&'static str>,
    report: &mut impl Write,
) -> Result<(), Error> {
    let mut satisfied = false;
    for (root, directory) in roots.roots().iter().zip(held) {
        let used = directory
            .was_used()
            .map_err(|source| Error::io("observe the use of a scratch root", source))?;
        satisfied |= used && required.is_none_or(|required| required == root.variable);
        let state = if used { "used" } else { "not used" };
        writeln!(report, "{} was {state}", root.variable).map_err(report_failure)?;
    }
    if satisfied {
        Ok(())
    } else {
        Err(Error::UnusedScratchRoots { required })
    }
}

fn observe_mount(directory: &HeldDirectory) -> Result<MountObservation, Error> {
    directory
        .mount()
        .map_err(|source| Error::io("observe the mount under a scratch root", source))
}
