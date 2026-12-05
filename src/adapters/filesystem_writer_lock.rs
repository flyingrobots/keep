//! Persistent, capability-relative filesystem writer exclusion.

use std::fs::{File, TryLockError};
use std::io;
use std::path::Path;

use crate::adapters::filesystem_directory::FilesystemDirectory as Dir;
use cap_fs_ext::{FollowSymlinks, MetadataExt, OpenOptionsFollowExt, OpenOptionsSyncExt};
use cap_std::ambient_authority;
use cap_std::fs::{Metadata, OpenOptions};
use rustix::fs::{FlockOperation, Mode, OFlags, flock, openat};
use rustix::io::Errno;

use super::{
    FilesystemEntryIdentity, FilesystemOperationRefusal, WriterLockAcquireError,
    WriterLockAcquirePhase,
};

#[cfg(test)]
#[path = "filesystem_writer_lock_tests.rs"]
mod tests;

const LOCK_FILE_NAME: &str = "writer.lock";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct FileIdentity {
    device: u64,
    inode: u64,
}

impl FileIdentity {
    fn read(file: &cap_std::fs::File) -> Result<Self, WriterLockAcquireError> {
        file.metadata()
            .map(|metadata| Self::from(&metadata))
            .map_err(|source| {
                WriterLockAcquireError::io(WriterLockAcquirePhase::VerifyFileIdentity, source)
            })
    }
}

impl From<&Metadata> for FileIdentity {
    fn from(metadata: &Metadata) -> Self {
        Self {
            device: metadata.dev(),
            inode: metadata.ino(),
        }
    }
}

/// Exclusive kernel-managed writer authority over one pinned store root.
///
/// The guard retains the opened root capability plus exclusive advisory locks
/// on the root inode and `writer.lock`. Dropping it closes both lock handles;
/// it never deletes, renames, truncates, or replaces protocol state.
#[must_use]
pub struct FilesystemWriterLock {
    directory: Dir,
    _root_lock_file: File,
    lock_file: File,
}

impl FilesystemWriterLock {
    /// Tries to acquire exclusive writer authority without blocking.
    ///
    /// The store root is pinned and nonblocking-locked before `writer.lock` is
    /// opened relative to it. The lock entry must already exist as a regular
    /// file and is opened without following symbolic links. After nonblocking
    /// file locking, the adapter reopens the directory entry and proves that it
    /// still names the locked device and inode before returning authority.
    ///
    /// # Errors
    ///
    /// Returns [`WriterLockAcquireError::Busy`] when another handle or process
    /// owns either lock. Other failures preserve their exact acquisition phase
    /// and I/O source. A missing lock file is never created by this operation.
    pub fn try_acquire(store_root: &Path) -> Result<Self, WriterLockAcquireError> {
        let directory =
            Dir::open_ambient_dir(store_root, ambient_authority()).map_err(|source| {
                WriterLockAcquireError::io(WriterLockAcquirePhase::OpenRoot, source)
            })?;
        Self::try_acquire_in(directory)
    }

    pub(super) fn try_acquire_in(directory: Dir) -> Result<Self, WriterLockAcquireError> {
        let root_lock_file = acquire_root(&directory)?;
        let lock_file = open_existing(&directory)?;
        Self::acquire(directory, root_lock_file, lock_file)
    }

    pub(super) fn initialize_in(directory: Dir) -> Result<Self, WriterLockAcquireError> {
        let root_lock_file = acquire_root(&directory)?;
        let lock_file = open_or_create(&directory)?;
        let guard = Self::acquire(directory, root_lock_file, lock_file)?;
        guard.lock_file.sync_all().map_err(|source| {
            WriterLockAcquireError::io(WriterLockAcquirePhase::SynchronizeFile, source)
        })?;
        Ok(guard)
    }

    fn acquire(
        directory: Dir,
        root_lock_file: File,
        lock_file: cap_std::fs::File,
    ) -> Result<Self, WriterLockAcquireError> {
        Self::acquire_with(directory, root_lock_file, lock_file, || {})
    }

    // The private synchronous seam runs under root-then-file locks. Production
    // supplies a no-op; tests may probe contention nonblockingly and replace
    // the entry here, but must never wait for another lock.
    fn acquire_with<F: FnOnce()>(
        directory: Dir,
        root_lock_file: File,
        lock_file: cap_std::fs::File,
        after_acquire: F,
    ) -> Result<Self, WriterLockAcquireError> {
        let metadata = lock_file.metadata().map_err(|source| {
            WriterLockAcquireError::io(WriterLockAcquirePhase::InspectFile, source)
        })?;
        if !metadata.is_file() {
            return Err(WriterLockAcquireError::NotRegular);
        }
        let expected_identity = FileIdentity::from(&metadata);
        let lock_file = lock_file.into_std();
        acquire_lock(&lock_file, WriterLockAcquirePhase::Acquire)?;
        after_acquire();
        verify_current_identity(&directory, expected_identity)?;
        Ok(Self {
            directory,
            _root_lock_file: root_lock_file,
            lock_file,
        })
    }

    pub(super) fn clone_directory(&self) -> std::io::Result<Dir> {
        self.directory.try_clone()
    }
}

fn acquire_root(directory: &Dir) -> Result<File, WriterLockAcquireError> {
    let descriptor = openat(
        directory,
        ".",
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC | OFlags::NOFOLLOW,
        Mode::empty(),
    )
    .map_err(|source| {
        WriterLockAcquireError::io(WriterLockAcquirePhase::AcquireRoot, source.into())
    })?;
    let file = File::from(descriptor);
    acquire_root_lock(&file)?;
    Ok(file)
}

fn acquire_root_lock(file: &File) -> Result<(), WriterLockAcquireError> {
    // Linux capability directories use `O_PATH`, which cannot be locked. Open a
    // read-only descriptor to the same pinned inode before reaching this step;
    // `flock` locks that directory descriptor without requiring write access.
    match flock(file, FlockOperation::NonBlockingLockExclusive) {
        Ok(()) => Ok(()),
        Err(source) if source == Errno::WOULDBLOCK => Err(WriterLockAcquireError::Busy),
        Err(source) => Err(WriterLockAcquireError::io(
            WriterLockAcquirePhase::AcquireRoot,
            source.into(),
        )),
    }
}

fn acquire_lock(file: &File, phase: WriterLockAcquirePhase) -> Result<(), WriterLockAcquireError> {
    match file.try_lock() {
        Ok(()) => Ok(()),
        Err(TryLockError::WouldBlock) => Err(WriterLockAcquireError::Busy),
        Err(TryLockError::Error(source)) => Err(WriterLockAcquireError::io(phase, source)),
    }
}

fn verify_current_identity(
    directory: &Dir,
    expected: FileIdentity,
) -> Result<(), WriterLockAcquireError> {
    let observed_file = directory
        .open_with(LOCK_FILE_NAME, &lock_options())
        .map_err(|source| {
            WriterLockAcquireError::io(WriterLockAcquirePhase::VerifyFileIdentity, source)
        })?;
    let observed = FileIdentity::read(&observed_file)?;
    if observed == expected {
        return Ok(());
    }
    Err(WriterLockAcquireError::io(
        WriterLockAcquirePhase::VerifyFileIdentity,
        io::Error::new(
            io::ErrorKind::InvalidData,
            FilesystemOperationRefusal::IdentityChanged {
                expected: FilesystemEntryIdentity::new(expected.device, expected.inode),
                observed: FilesystemEntryIdentity::new(observed.device, observed.inode),
            },
        ),
    ))
}

fn open_or_create(directory: &Dir) -> Result<cap_std::fs::File, WriterLockAcquireError> {
    let mut options = lock_options();
    options.create_new(true);
    match directory.open_with(LOCK_FILE_NAME, &options) {
        Ok(file) => Ok(file),
        Err(source) if source.kind() == io::ErrorKind::AlreadyExists => open_existing(directory),
        Err(source) => Err(WriterLockAcquireError::io(
            WriterLockAcquirePhase::OpenFile,
            source,
        )),
    }
}

fn open_existing(directory: &Dir) -> Result<cap_std::fs::File, WriterLockAcquireError> {
    directory
        .open_with(LOCK_FILE_NAME, &lock_options())
        .map_err(|source| WriterLockAcquireError::io(WriterLockAcquirePhase::OpenFile, source))
}

fn lock_options() -> OpenOptions {
    let mut options = OpenOptions::new();
    options
        .read(true)
        .write(true)
        .follow(FollowSymlinks::No)
        .nonblock(true);
    options
}
