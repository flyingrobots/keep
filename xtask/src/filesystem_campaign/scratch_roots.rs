//! This module owns the scratch roots a campaign uses and their placement.
//!
//! Keep's tests take their scratch root from one variable and the crash matrix
//! takes its own from another, so both are set and both are checked.

use std::io;
use std::path::{Path, PathBuf};

use super::error::FilesystemCampaignError as Error;
use super::filesystem_kind::FilesystemKind;
use super::held_directory::HeldDirectory;
use super::mount_observation::{MountObservation, mount_table_path};

/// The variables that select a scratch root, in the order they are checked.
pub(super) const VARIABLES: [&str; 2] = ["KEEP_TEST_SCRATCH_ROOT", "TMPDIR"];

/// One environment variable and the directory it selects.
pub(super) struct ScratchRoot {
    pub(super) variable: &'static str,
    pub(super) path: PathBuf,
}

/// Every scratch root of a campaign and the image mount they must be on.
pub(super) struct ScratchRoots {
    image: PathBuf,
    mount_point: PathBuf,
    roots: [ScratchRoot; 2],
}

impl ScratchRoots {
    /// Names the two scratch roots on `image`, mounted at `mount_point`.
    pub(super) fn on(image: &Path, mount_point: &Path) -> Self {
        let [tests, crashes] = VARIABLES;
        Self {
            image: image.to_owned(),
            mount_point: mount_point.to_owned(),
            roots: [
                ScratchRoot {
                    variable: tests,
                    path: mount_point.join("scratch"),
                },
                ScratchRoot {
                    variable: crashes,
                    path: mount_point.join("tmp"),
                },
            ],
        }
    }

    /// The roots, in the order they are checked and reported.
    pub(super) const fn roots(&self) -> &[ScratchRoot; 2] {
        &self.roots
    }

    /// Opens every root, in the same order.
    pub(super) fn open(&self) -> io::Result<[HeldDirectory; 2]> {
        let [tests, crashes] = &self.roots;
        Ok([
            HeldDirectory::open(&tests.path)?,
            HeldDirectory::open(&crashes.path)?,
        ])
    }

    /// Refuses unless `observed`, the mount under `root`, is the requested
    /// kind with default settings and is the mount this command made.
    ///
    /// The kind alone is not enough: a runner whose own filesystem is ext4
    /// would pass a request for ext4 without the provisioned one. The mount
    /// point alone is not enough either: anything can be mounted there.
    pub(super) fn admit(
        &self,
        requested: FilesystemKind,
        root: &ScratchRoot,
        observed: &MountObservation,
    ) -> Result<(), Error> {
        let altered = requested
            .refused_options()
            .iter()
            .any(|option| observed.has_option(option));
        let placed = observed.filesystem_type == requested.identifier()
            && observed.is_image_at(&self.image, &self.mount_point);
        if placed && !altered {
            return Ok(());
        }
        Err(Error::Misplaced {
            variable: root.variable,
            requested,
            expected_mount: mount_table_path(&self.mount_point),
            observed: Box::new(observed.clone()),
        })
    }
}
