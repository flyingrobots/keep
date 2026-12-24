//! This module owns refusals of the admitted native filesystem profile.
//!
//! Each refusal travels as the payload of the `Unsupported` `io::Error` a
//! platform adapter returns from root opening or directory admission, so
//! callers recover it with `io::Error::get_ref` and `downcast_ref` instead of
//! parsing a message.

use std::error::Error;
use std::fmt;

/// The step of the ext4 journal observation that gave no answer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum Ext4JournalObservation {
    /// Opening `/sys` as a sysfs filesystem.
    Sysfs,
    /// Naming the directory's device through `/sys/dev/block` and
    /// `/sys/class/block`.
    DeviceName,
    /// Reading `/sys/fs/ext4/<device>/journal_task`.
    JournalState,
}

impl fmt::Display for Ext4JournalObservation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Sysfs => "opening /sys",
            Self::DeviceName => "naming the device in /sys/dev/block and /sys/class/block",
            Self::JournalState => "reading journal_task in /sys/fs/ext4",
        })
    }
}

/// Why a directory is outside the admitted native filesystem profile.
///
/// Variants name one unmet requirement each. A platform adapter reports the
/// first unmet requirement in its documented order, so one refusal does not
/// prove the remaining requirements hold. Evidence fields carry filesystem
/// type names, magic numbers and flags, never content bytes or physical paths.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum FilesystemProfileRefusal {
    /// macOS admits only APFS; the directory is on another filesystem.
    ApfsRequired {
        /// The 16 bytes of the filesystem type name field as `statfs` filled
        /// it. A shorter name is followed by a NUL byte; a name that fills the
        /// field has none.
        observed: [u8; 16],
    },
    /// Linux admits only ext4; the directory is on another filesystem.
    ///
    /// Both fields hold the host's raw filesystem word, widened without loss.
    /// Neither is a canonical magic: on a target whose word is a signed 32-bit
    /// integer, a magic above `i32::MAX` appears here as a negative number.
    /// Compare `observed` with `expected`, not with a constant from elsewhere.
    Ext4Required {
        /// The constant the adapter compares against: the ext4 superblock
        /// magic as this host's filesystem word.
        expected: i128,
        /// The filesystem word `statfs` reported for the directory.
        observed: i128,
    },
    /// The directory does not show that its filesystem has extents. ext2 and
    /// ext3 lack them. So do some directories on ext4: small ones with the
    /// `inline_data` feature, and those made before an upgrade from ext3.
    Ext4ExtentsNotObserved {
        /// The inode flags the directory reported.
        inode_flags: u32,
    },
    /// The mounted ext filesystem reports that it uses no journal: it is ext2, or
    /// ext4 without a journal in use.
    Ext4JournalNotInUse,
    /// `/sys` does not show whether the filesystem uses a journal: it is hidden or
    /// not readable, or it does not name the device for certain.
    Ext4JournalUnobserved {
        /// The major number of the directory's device.
        device_major: u32,
        /// The minor number of the directory's device.
        device_minor: u32,
        /// The step that gave no answer.
        step: Ext4JournalObservation,
        /// The operating system's error number, when the step failed with one.
        os_error: Option<i32>,
    },
    /// The directory's mount is read-only.
    ReadOnlyMount,
    /// The directory's mount is not local to this host.
    RemoteMount,
    /// The directory folds case, so one name can answer for another.
    CaseFoldingDirectory {
        /// The inode flags the directory reported.
        inode_flags: u32,
    },
    /// The kernel did not report every field the directory coordinate needs.
    CoordinateUnobserved {
        /// The `statx` field mask that was required.
        required: u32,
        /// The `statx` field mask the kernel filled.
        observed: u32,
    },
    /// The root path carries a prefix component no admitted platform has.
    RootPrefix,
}

impl fmt::Display for FilesystemProfileRefusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::ApfsRequired { .. } => "directory is not on an APFS volume",
            Self::Ext4Required { .. } => "directory is not on an ext4 filesystem",
            Self::Ext4ExtentsNotObserved { .. } => {
                "directory has no extents flag, and Keep needs ext4 with a journal in use; \
                 check that the filesystem is not ext2 or ext3; on ext4 with inline_data use a \
                 filesystem without it; on ext4 upgraded from ext3 run chattr +e on every directory \
                 of the store, or copy it into a new directory"
            }
            Self::Ext4JournalNotInUse => {
                "ext filesystem uses no journal, and Keep needs ext4 with a journal in use; \
                 check that it is ext4 with the has_journal feature and is not mounted with noload"
            }
            Self::Ext4JournalUnobserved {
                device_major,
                device_minor,
                step,
                os_error,
            } => {
                write!(
                    formatter,
                    "Keep needs ext4 with a journal in use, and {step} did not show one for device \
                     {device_major}:{device_minor}"
                )?;
                if let Some(code) = os_error {
                    let error = std::io::Error::from_raw_os_error(*code);
                    write!(formatter, ": {error}")?;
                }
                "; check that sysfs is mounted at /sys and can be read"
            }
            Self::ReadOnlyMount => "directory is on a read-only mount",
            Self::RemoteMount => "directory is not on a local mount",
            Self::CaseFoldingDirectory { .. } => "directory folds case",
            Self::CoordinateUnobserved { .. } => "directory coordinate was not fully observed",
            Self::RootPrefix => "unsupported root prefix",
        };
        formatter.write_str(text)
    }
}

impl Error for FilesystemProfileRefusal {}

impl FilesystemProfileRefusal {
    /// Every profile refusal is `Unsupported`, as the messages it replaces were.
    pub(super) fn into_io(self) -> std::io::Error {
        std::io::Error::new(std::io::ErrorKind::Unsupported, self)
    }
}
