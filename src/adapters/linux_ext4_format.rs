//! This module owns telling ext4 from the other formats of the ext family.
//!
//! ext2, ext3 and ext4 share one superblock magic, and the `ext4` driver mounts
//! all three. What separates them is the features of the mounted superblock,
//! read through the descriptor of the admitted directory. A kernel that does
//! not know that request is asked in another way (`linux_ext4_journal`); any
//! other failure to observe is a refusal.

use std::io;
use std::os::fd::AsFd;

use ext4_feature_request::{Ext4Features, read_features};
use rustix::io::Errno;

use super::filesystem_profile_refusal::FilesystemProfileRefusal as Refusal;

mod linux_ext4_journal;
pub(super) use linux_ext4_journal::Ext4Directory;

/// `EXT4_FEATURE_COMPAT_HAS_JOURNAL`: the filesystem has a journal.
const HAS_JOURNAL: u32 = 0x0004;
/// `EXT4_FEATURE_INCOMPAT_RECOVER`: on a writable mount, the journal is in use.
const RECOVER: u32 = 0x0004;
/// `EXT4_FEATURE_INCOMPAT_EXTENTS`: files can be mapped by extents.
const EXTENTS: u32 = 0x0040;

/// Refuses a writable directory of the ext family unless its filesystem is
/// ext4 with a journal in use.
pub(super) fn admit(directory: impl AsFd, observed: Ext4Directory) -> io::Result<()> {
    admit_observed(read_features(directory), || {
        linux_ext4_journal::admit(observed)
    })
}

/// Decides from the answer to the feature request, and calls `fallback` only
/// when the kernel does not know the request.
fn admit_observed(
    answer: io::Result<Ext4Features>,
    fallback: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    match answer {
        Ok(features) => admit_features(features),
        Err(source) if source.raw_os_error() == Some(Errno::NOTTY.raw_os_error()) => fallback(),
        Err(source) => Err(Refusal::Ext4FeaturesUnobserved {
            code: source.raw_os_error(),
        }
        .into_io()),
    }
}

fn admit_features(features: Ext4Features) -> io::Result<()> {
    let required = RECOVER | EXTENTS;
    if features.compatible & HAS_JOURNAL != 0 && features.incompatible & required == required {
        return Ok(());
    }
    Err(Refusal::Ext4FeaturesMissing {
        compatible: features.compatible,
        incompatible: features.incompatible,
    }
    .into_io())
}

#[cfg(test)]
#[path = "linux_ext4_format_tests.rs"]
mod tests;
