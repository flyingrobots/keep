//! This module owns the open descriptor a campaign keeps on a scratch root.
//!
//! The descriptor stays on the admitted directory whatever happens to its
//! path. Marking and use are therefore read from it and not from the path. It
//! also keeps the mount alive, so the mount's identifier is not given to
//! another one; it has to be dropped before the filesystem is unmounted.

use std::fmt;
use std::fs::File;
use std::io;
use std::os::unix::fs::MetadataExt as _;
use std::path::Path;
use std::time::SystemTime;

use super::mount_observation::MountObservation;

/// An opened directory and which directory it is.
pub(super) struct HeldDirectory {
    directory: File,
    device: u64,
    inode: u64,
}

impl HeldDirectory {
    /// Opens the directory that `path` leads to now.
    pub(super) fn open(path: &Path) -> io::Result<Self> {
        let directory = File::open(path)?;
        let metadata = directory.metadata()?;
        Ok(Self {
            device: metadata.dev(),
            inode: metadata.ino(),
            directory,
        })
    }

    /// Observes the mount that holds the opened directory.
    pub(super) fn mount(&self) -> io::Result<MountObservation> {
        MountObservation::of_opened(&self.directory)
    }

    /// Whether both descriptors are on one directory.
    pub(super) const fn is_same_as(&self, other: &Self) -> bool {
        self.device == other.device && self.inode == other.inode
    }

    /// Gives the directory a modification time that no campaign can leave.
    pub(super) fn mark_unused(&self) -> io::Result<()> {
        self.directory.set_modified(SystemTime::UNIX_EPOCH)
    }

    /// Whether an entry was made or removed in it since it was marked.
    pub(super) fn was_used(&self) -> io::Result<bool> {
        let modified = self.directory.metadata()?.modified()?;
        Ok(modified != SystemTime::UNIX_EPOCH)
    }
}

impl fmt::Display for HeldDirectory {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "device={} inode={}", self.device, self.inode)
    }
}
