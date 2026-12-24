//! This module owns the image file and mount point one campaign makes.
//!
//! Removal is never recursive. It names the three entries this module
//! created and removes each with a call that refuses a non-empty directory,
//! so an unexpected file, a live mount or a wrong path stops it instead of
//! being deleted. There is no `Drop` removal: the caller releases the
//! workspace explicitly and reports a failure.

use std::fs::{self, File};
use std::io;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

const NAME_PREFIX: &str = "keep-fs-";
const CREATION_ATTEMPTS: u16 = 1_024;
/// The unit of `st_blocks`, whatever the filesystem's own block size is.
const BLOCK_BYTES: u64 = 512;
static NEXT_WORKSPACE: AtomicU64 = AtomicU64::new(0);

/// A directory this process created, holding one image and one mount point.
///
/// The names are short because crash-matrix sockets are made below them and a
/// Unix socket path has about 100 bytes.
pub(super) struct ImageWorkspace {
    root: PathBuf,
}

impl ImageWorkspace {
    /// Creates one new directory beneath `parent`; an existing one is never
    /// adopted.
    ///
    /// Mounts are recognized by paths read as text. Bytes that are not UTF-8 are
    /// replaced there by one character, so a parent with either is refused:
    /// another path could have the same spelling.
    pub(super) fn create_in(parent: &Path) -> io::Result<Self> {
        let parent = parent.canonicalize()?;
        if parent
            .to_str()
            .is_none_or(|path| path.contains(char::REPLACEMENT_CHARACTER))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the temporary directory's path is not exact UTF-8 text",
            ));
        }
        for _ in 0_u16..CREATION_ATTEMPTS {
            let sequence = NEXT_WORKSPACE.fetch_add(1, Ordering::Relaxed);
            let root = parent.join(format!("{NAME_PREFIX}{}-{sequence}", std::process::id()));
            match fs::create_dir(&root) {
                Ok(()) => return Ok(Self { root }),
                Err(source) if source.kind() == io::ErrorKind::AlreadyExists => {}
                Err(source) => return Err(source),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "filesystem workspace collision bound exhausted",
        ))
    }

    /// Creates the mount point and an image with `bytes` of reserved space.
    ///
    /// Reserving refuses a full disk here, before any test runs. A sparse
    /// image would report it later, as I/O errors inside the tested volume.
    pub(super) fn populate(&self, bytes: u64) -> io::Result<()> {
        fs::create_dir(self.mount_point())?;
        let image = File::create_new(self.image())?;
        reserve(&image, bytes)
    }

    /// Reserves again what making the filesystem gave back to the host.
    ///
    /// Even without discarding, `mkfs` writes zeros by punching holes where the
    /// host filesystem, such as tmpfs, cannot zero a range. Reserving allocates
    /// those holes and changes no written block.
    pub(super) fn restore_reservation(&self, bytes: u64) -> io::Result<()> {
        reserve(&File::options().write(true).open(self.image())?, bytes)?;
        self.require_reserved(bytes)
    }

    /// Refuses an image that has less than `bytes` of space of its own.
    pub(super) fn require_reserved(&self, bytes: u64) -> io::Result<()> {
        let allocated = allocated_bytes(fs::metadata(self.image())?.blocks())?;
        if allocated >= bytes {
            return Ok(());
        }
        Err(io::Error::other(format!(
            "the image has {allocated} of {bytes} bytes reserved"
        )))
    }

    /// Other workspaces beside this one, by name only.
    pub(super) fn others(&self) -> io::Result<Vec<PathBuf>> {
        let Some(parent) = self.root.parent() else {
            return Ok(Vec::new());
        };
        let mut others = Vec::new();
        for entry in fs::read_dir(parent)? {
            let entry = entry?;
            let named = entry.file_name().to_string_lossy().starts_with(NAME_PREFIX);
            if named && entry.path() != self.root {
                others.push(entry.path());
            }
        }
        others.sort_unstable();
        Ok(others)
    }

    /// The directory that holds everything the campaign makes.
    pub(super) fn root(&self) -> &Path {
        &self.root
    }

    /// The image file.
    pub(super) fn image(&self) -> PathBuf {
        self.root.join("image")
    }

    /// The directory the image is mounted on.
    pub(super) fn mount_point(&self) -> PathBuf {
        self.root.join("m")
    }

    /// Removes the mount point, the image and the workspace, in that order.
    ///
    /// The mount point goes first: while the image is still mounted the kernel
    /// refuses to remove it, and the image is then kept too.
    pub(super) fn remove(&self) -> io::Result<()> {
        absent_is_removed(fs::remove_dir(self.mount_point()))?;
        absent_is_removed(fs::remove_file(self.image()))?;
        fs::remove_dir(&self.root)
    }
}

/// The size of `blocks`; a count that no size can hold is refused.
pub(super) fn allocated_bytes(blocks: u64) -> io::Result<u64> {
    blocks.checked_mul(BLOCK_BYTES).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("the image reports {blocks} blocks, more than a size can hold"),
        )
    })
}

fn reserve(image: &File, bytes: u64) -> io::Result<()> {
    rustix::fs::fallocate(image, rustix::fs::FallocateFlags::empty(), 0, bytes)?;
    Ok(())
}

fn absent_is_removed(removal: io::Result<()>) -> io::Result<()> {
    match removal {
        Err(source) if source.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}
