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
    /// The mounted superblock lacks a feature of the ext4 profile: the filesystem
    /// is ext2 or ext3, or ext4 without a journal in use.
    Ext4FeaturesMissing {
        /// The compatible feature word. The profile requires `has_journal`, `0x4`.
        compatible: u32,
        /// The incompatible feature word. The profile requires `recover`, `0x4`,
        /// and `extents`, `0x40`.
        incompatible: u32,
    },
    /// The kernel knows the request for the ext4 features and it failed.
    Ext4FeaturesUnobserved {
        /// The operating system's error code, when it gave one.
        code: Option<i32>,
    },
    /// The directory does not show that its filesystem has extents. ext2 and
    /// ext3 lack them.
    Ext4ExtentsNotObserved {
        /// The inode flags the directory reported.
        inode_flags: u32,
    },
    /// The mounted ext filesystem reports that it uses no journal: it is ext2, or
    /// ext4 without a journal in use.
    Ext4JournalNotInUse,
    /// It cannot be read whether the filesystem uses a journal, or the device has
    /// no certain name.
    Ext4JournalUnobserved {
        /// The major number of the directory's device.
        device_major: u32,
        /// The minor number of the directory's device.
        device_minor: u32,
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
            Self::Ext4FeaturesMissing { .. } => {
                "directory is on an ext filesystem without the ext4 features Keep requires"
            }
            Self::Ext4FeaturesUnobserved { .. } => "ext4 features could not be observed",
            Self::Ext4ExtentsNotObserved { .. } => {
                "directory does not show that its ext filesystem has extents"
            }
            Self::Ext4JournalNotInUse => "ext filesystem uses no journal",
            Self::Ext4JournalUnobserved { .. } => "ext4 journal could not be observed",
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
