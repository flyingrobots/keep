//! This module owns the scratch roots a campaign uses and their placement.
//!
//! Keep's tests take their scratch root from one variable and the crash matrix
//! takes its own from another, so both are set and both are checked.

use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::error::FilesystemCampaignError as Error;
use super::filesystem_kind::FilesystemKind;
use super::mount_observation::{MountObservation, mount_table_path};

/// One environment variable and the directory it selects.
pub(super) struct ScratchRoot {
    pub(super) variable: &'static str,
    pub(super) path: PathBuf,
}

/// Every scratch root of a campaign and the mount they must be on.
pub(super) struct ScratchRoots {
    mount_point: PathBuf,
    roots: [ScratchRoot; 2],
}

impl ScratchRoots {
    /// Names the two scratch roots on the filesystem at `mount_point`.
    pub(super) fn on(mount_point: &Path) -> Self {
        Self {
            mount_point: mount_point.to_owned(),
            roots: [
                ScratchRoot {
                    variable: "KEEP_TEST_SCRATCH_ROOT",
                    path: mount_point.join("scratch"),
                },
                ScratchRoot {
                    variable: "TMPDIR",
                    path: mount_point.join("tmp"),
                },
            ],
        }
    }

    /// The roots, in the order they are checked and reported.
    pub(super) const fn roots(&self) -> &[ScratchRoot; 2] {
        &self.roots
    }

    /// Refuses unless `observed`, the mount under `root`, is the requested
    /// kind with default settings and is the mount this command made.
    ///
    /// The kind alone is not enough: a runner whose own filesystem is ext4
    /// would pass a request for ext4 without the provisioned one.
    pub(super) fn admit(
        &self,
        requested: FilesystemKind,
        root: &ScratchRoot,
        observed: &MountObservation,
    ) -> Result<(), Error> {
        let expected_mount = mount_table_path(&self.mount_point);
        let altered = requested
            .refused_options()
            .iter()
            .any(|option| observed.has_option(option));
        let placed = observed.filesystem_type == requested.identifier()
            && observed.mount_point == expected_mount;
        if placed && !altered {
            return Ok(());
        }
        Err(Error::Misplaced {
            variable: root.variable,
            requested,
            expected_mount,
            observed: Box::new(observed.clone()),
        })
    }

    /// Gives every root a modification time that no campaign can leave.
    pub(super) fn mark_unused(&self) -> io::Result<()> {
        for root in &self.roots {
            File::open(&root.path)?.set_modified(SystemTime::UNIX_EPOCH)?;
        }
        Ok(())
    }
}

impl ScratchRoot {
    /// Whether an entry was made or removed here since the root was marked.
    pub(super) fn was_used(&self) -> io::Result<bool> {
        let modified = self.path.metadata()?.modified()?;
        Ok(modified != SystemTime::UNIX_EPOCH)
    }
}
