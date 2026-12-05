//! This module owns refusals of the admitted native filesystem profile.
//!
//! Each refusal travels as the payload of the `Unsupported` `io::Error` a
//! platform adapter returns from root opening or directory admission, so
//! callers recover it with `io::Error::get_ref` and `downcast_ref` instead of
//! parsing a message.

use std::error::Error;
use std::fmt;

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
        /// The NUL-terminated filesystem type name as `statfs` reported it.
        observed: [u8; 16],
    },
    /// Linux admits only ext4; the directory is on another filesystem.
    Ext4Required {
        /// The ext4 superblock magic.
        expected: i128,
        /// The superblock magic `statfs` reported, widened without loss.
        observed: i128,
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
        formatter.write_str(match self {
            Self::ApfsRequired { .. } => "directory is not on an APFS volume",
            Self::Ext4Required { .. } => "directory is not on an ext4 filesystem",
            Self::ReadOnlyMount => "directory is on a read-only mount",
            Self::RemoteMount => "directory is not on a local mount",
            Self::CaseFoldingDirectory { .. } => "directory folds case",
            Self::CoordinateUnobserved { .. } => "directory coordinate was not fully observed",
            Self::RootPrefix => "unsupported root prefix",
        })
    }
}

impl Error for FilesystemProfileRefusal {}

impl FilesystemProfileRefusal {
    /// Every profile refusal is `Unsupported`, as the messages it replaces were.
    pub(super) fn into_io(self) -> std::io::Error {
        std::io::Error::new(std::io::ErrorKind::Unsupported, self)
    }
}
