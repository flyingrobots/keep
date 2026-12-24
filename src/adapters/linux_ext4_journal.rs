//! This module owns telling ext4 from ext2 and ext3 with safe observations.
//!
//! The three formats share one superblock magic, and the `ext4` driver mounts
//! them all. Two observations together tell ext4 from the others. The
//! directory's own extents flag shows that the filesystem had extents when the
//! directory was made, which leaves out ext3.
//! `/sys/fs/ext4/<device>/journal_task` shows that the mount uses a journal,
//! which leaves out ext2. The second one is found by device number and name, so
//! both directions of that lookup have to agree. What cannot be observed is a
//! refusal. A failure that says nothing about the filesystem, such as a process
//! without free descriptors, stays the I/O error it is.

use std::ffi::OsStr;
use std::io::{self, Read as _};
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::path::Path;

use rustix::fs::{CWD, Mode, OFlags, ResolveFlags, fstatfs, openat2, readlinkat};
use rustix::io::Errno;

use super::filesystem_profile_refusal::{
    Ext4JournalObservation as Step, FilesystemProfileRefusal as Refusal,
};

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

/// A step that gave no answer, and the error it failed with if there was one.
#[derive(Debug)]
struct Unobserved {
    step: Step,
    error: Option<io::Error>,
}

impl Unobserved {
    /// The step was made, and what it read is not an answer.
    const fn at(step: Step) -> Self {
        Self { step, error: None }
    }

    fn failed(step: Step, error: impl Into<io::Error>) -> Self {
        let error = Some(error.into());
        Self { step, error }
    }

    /// The typed refusal, or the error itself when it does not say that the
    /// observation is missing or withheld here.
    fn into_io(self, directory: Ext4Directory) -> io::Error {
        let os_error = match self.error {
            Some(error) if !withholds_the_observation(&error) => return error,
            error => error.and_then(|error| error.raw_os_error()),
        };
        Refusal::Ext4JournalUnobserved {
            device_major: directory.device_major,
            device_minor: directory.device_minor,
            step: self.step,
            os_error,
        }
        .into_io()
    }
}

/// Whether the error says that `/sys` lacks the entry, has another shape or may
/// not be read. An error without a number is text that is not UTF-8.
fn withholds_the_observation(error: &io::Error) -> bool {
    matches!(
        Errno::from_io_error(error),
        None | Some(
            Errno::NOENT
                | Errno::NOTDIR
                | Errno::ACCESS
                | Errno::PERM
                | Errno::LOOP
                | Errno::XDEV
                | Errno::INVAL
        )
    )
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
    let observed = open()
        .map_err(|error| Unobserved::failed(Step::Sysfs, error))
        .and_then(|sysfs| observe_journal(&sysfs, directory.device_major, directory.device_minor));
    match observed {
        Ok(Journal::InUse) => Ok(()),
        Ok(Journal::Absent) => Err(Refusal::Ext4JournalNotInUse.into_io()),
        Err(unobserved) => Err(unobserved.into_io(directory)),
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

/// Reads whether the ext4 filesystem on the device uses a journal. There is no
/// answer when the device has no certain name or an attribute is not as expected.
fn observe_journal(sysfs: impl AsFd, major: u32, minor: u32) -> Result<Journal, Unobserved> {
    let sysfs = sysfs.as_fd();
    let link = read_link(sysfs, &format!("dev/block/{major}:{minor}"))?;
    let name = Path::new(&link)
        .file_name()
        .and_then(OsStr::to_str)
        .ok_or(Unobserved::at(Step::DeviceName))?;
    // Both links name the device's own directory. They are compared and not
    // followed: they contain `..`, and below a fixed directory `openat2` answers
    // `EAGAIN` for such a path when any rename on the machine races it.
    if read_link(sysfs, &format!("class/block/{name}"))? != link {
        return Err(Unobserved::at(Step::DeviceName));
    }
    let task = read_attribute(sysfs, &format!("fs/ext4/{name}/journal_task"))?;
    match task.as_str() {
        "<none>" => Ok(Journal::Absent),
        // The journal thread's process number, which is 0 in a process
        // namespace that does not contain the thread.
        number if !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()) => {
            Ok(Journal::InUse)
        }
        _ => Err(Unobserved::at(Step::JournalState)),
    }
}

fn read_link(sysfs: BorrowedFd<'_>, path: &str) -> Result<String, Unobserved> {
    let link = readlinkat(sysfs, path, Vec::new())
        .map_err(|error| Unobserved::failed(Step::DeviceName, error))?;
    link.into_string()
        .map_err(|_| Unobserved::at(Step::DeviceName))
}

/// Reads one short attribute line without leaving the opened filesystem.
fn read_attribute(sysfs: BorrowedFd<'_>, path: &str) -> Result<String, Unobserved> {
    let failed = |error: io::Error| Unobserved::failed(Step::JournalState, error);
    let attribute = openat2(
        sysfs,
        path,
        OFlags::RDONLY | OFlags::CLOEXEC,
        Mode::empty(),
        ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_XDEV,
    )
    .map_err(|error| failed(error.into()))?;
    let mut line = String::new();
    std::fs::File::from(attribute)
        .take(ATTRIBUTE_BYTES)
        .read_to_string(&mut line)
        .map_err(failed)?;
    line.strip_suffix('\n')
        .map(str::to_owned)
        .ok_or(Unobserved::at(Step::JournalState))
}

#[cfg(test)]
#[path = "linux_ext4_journal_tests.rs"]
mod tests;
