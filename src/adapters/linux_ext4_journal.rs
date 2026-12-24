//! This module owns telling ext4 from ext2 and ext3 with safe observations.
//!
//! The three formats share one superblock magic, and the `ext4` driver mounts
//! them all. Two observations together tell ext4 from the others. The
//! directory's own extents flag shows that the filesystem had extents when the
//! directory was made, which leaves out ext3.
//! `/sys/fs/ext4/<device>/journal_task` shows that the mount uses a journal,
//! which leaves out ext2. The second one is found by device number and name, so
//! both directions of that lookup have to agree. Whatever cannot be read is a
//! refusal.

use std::io::{self, Read as _};
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::path::Path;

use rustix::fs::{CWD, Mode, OFlags, ResolveFlags, fstatfs, openat2, readlinkat};

use super::filesystem_profile_refusal::FilesystemProfileRefusal as Refusal;

/// `EXT4_EXTENTS_FL`: the inode is mapped by extents.
const EXTENTS_FLAG: u32 = 0x0008_0000;
const SYSFS_MAGIC: rustix::fs::FsWord = 0x6265_6572;
/// More than any device number or process number needs.
const ATTRIBUTE_BYTES: u64 = 64;

/// What `statx` and the inode flags already told about the directory.
#[derive(Clone, Copy)]
pub(super) struct Ext4Directory {
    pub(super) inode_flags: u32,
    pub(super) device_major: u32,
    pub(super) device_minor: u32,
}

/// Whether the mounted filesystem uses a journal.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Journal {
    InUse,
    Absent,
}

/// Refuses the directory unless both observations are made and hold.
pub(super) fn admit(directory: Ext4Directory) -> io::Result<()> {
    admit_through(directory, open_sysfs)
}

fn admit_through(
    directory: Ext4Directory,
    open: impl FnOnce() -> io::Result<OwnedFd>,
) -> io::Result<()> {
    if directory.inode_flags & EXTENTS_FLAG == 0 {
        return Err(Refusal::Ext4ExtentsNotObserved {
            inode_flags: directory.inode_flags,
        }
        .into_io());
    }
    let (device_major, device_minor) = (directory.device_major, directory.device_minor);
    let journal = open()
        .ok()
        .and_then(|sysfs| observe_journal(&sysfs, device_major, device_minor));
    match journal {
        Some(Journal::InUse) => Ok(()),
        Some(Journal::Absent) => Err(Refusal::Ext4JournalNotInUse.into_io()),
        None => Err(Refusal::Ext4JournalUnobserved {
            device_major,
            device_minor,
        }
        .into_io()),
    }
}

fn open_sysfs() -> io::Result<OwnedFd> {
    let sysfs = openat2(
        CWD,
        "/sys",
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
        ResolveFlags::NO_SYMLINKS,
    )?;
    if fstatfs(&sysfs)?.f_type == SYSFS_MAGIC {
        Ok(sysfs)
    } else {
        Err(io::ErrorKind::Unsupported.into())
    }
}

/// Reads whether the ext4 filesystem on the device uses a journal; `None` when
/// the device has no certain name or an attribute is not as expected.
fn observe_journal(sysfs: impl AsFd, major: u32, minor: u32) -> Option<Journal> {
    let sysfs = sysfs.as_fd();
    let link = read_link(sysfs, &format!("dev/block/{major}:{minor}"))?;
    let name = Path::new(&link).file_name()?.to_str()?;
    // Both links name the device's own directory. They are compared and not
    // followed: they contain `..`, and below a fixed directory `openat2` answers
    // `EAGAIN` for such a path when any rename on the machine races it.
    if read_link(sysfs, &format!("class/block/{name}"))? != link {
        return None;
    }
    let task = read_attribute(sysfs, &format!("fs/ext4/{name}/journal_task"))?;
    match task.as_str() {
        "<none>" => Some(Journal::Absent),
        // The journal thread's process number, which is 0 in a process
        // namespace that does not contain the thread.
        number if !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()) => {
            Some(Journal::InUse)
        }
        _ => None,
    }
}

fn read_link(sysfs: BorrowedFd<'_>, path: &str) -> Option<String> {
    let link = readlinkat(sysfs, path, Vec::new()).ok()?;
    link.into_string().ok()
}

/// Reads one short attribute line without leaving the opened filesystem.
fn read_attribute(sysfs: BorrowedFd<'_>, path: &str) -> Option<String> {
    let attribute = openat2(
        sysfs,
        path,
        OFlags::RDONLY | OFlags::CLOEXEC,
        Mode::empty(),
        ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_XDEV,
    )
    .ok()?;
    let mut line = String::new();
    std::fs::File::from(attribute)
        .take(ATTRIBUTE_BYTES)
        .read_to_string(&mut line)
        .ok()?;
    line.strip_suffix('\n').map(str::to_owned)
}

#[cfg(test)]
#[path = "linux_ext4_journal_tests.rs"]
mod tests;
