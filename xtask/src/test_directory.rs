//! This module owns collision-resistant, scoped filesystem test directories.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

const CREATION_ATTEMPTS: u16 = 1_024;
static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);

/// A collision-resistant temporary directory removed at the explicit boundary.
pub(crate) struct TestDirectory {
    path: PathBuf,
    active: bool,
}

impl TestDirectory {
    /// Creates one unique directory beneath the platform temporary directory.
    pub(crate) fn create(label: &str) -> Result<Self, io::Error> {
        Self::create_in(&std::env::temp_dir(), label)
    }

    /// Creates one unique directory beneath `parent`.
    ///
    /// Use this when the path length matters, such as for a Unix socket, and
    /// the host's temporary directory may be arbitrarily long.
    pub(crate) fn create_in(parent: &Path, label: &str) -> Result<Self, io::Error> {
        for _ in 0_u16..CREATION_ATTEMPTS {
            let sequence = next_sequence()?;
            let path = parent.join(format!("keep-{label}-{}-{sequence}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => return Ok(Self { path, active: true }),
                Err(source) if source.kind() == io::ErrorKind::AlreadyExists => {}
                Err(source) => return Err(source),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "test directory collision bound exhausted",
        ))
    }

    /// Returns the exact directory path owned by this scope.
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// Removes the exact owned directory tree and disables drop fallback.
    pub(crate) fn close(mut self) -> Result<(), io::Error> {
        let removal = match fs::remove_dir_all(&self.path) {
            Err(source) if source.kind() == io::ErrorKind::NotFound => Ok(()),
            result => result,
        };
        removal?;
        self.active = false;
        Ok(())
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        if self.active {
            drop(fs::remove_dir_all(&self.path));
        }
    }
}

fn next_sequence() -> Result<u64, io::Error> {
    NEXT_DIRECTORY
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |current| {
            current.checked_add(1)
        })
        .map_err(|_| io::Error::other("test directory sequence exhausted"))
}

#[cfg(test)]
mod tests {
    use super::TestDirectory;

    #[test]
    fn scoped_test_directories_do_not_reuse_live_paths() -> Result<(), std::io::Error> {
        let first = TestDirectory::create("collision-law")?;
        let second = TestDirectory::create("collision-law")?;
        assert_ne!(first.path(), second.path());
        first.close()?;
        second.close()
    }
}
