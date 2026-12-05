//! Linux filesystem platform-profile laws.

use std::io;

use super::{
    COORDINATE_FIELDS, admit_linux_properties, linux_directory_coordinate,
    require_coordinate_fields,
};
use crate::adapters::filesystem_platform_profile::PROTOCOL_DIRECTORIES;
use crate::adapters::filesystem_profile_refusal::FilesystemProfileRefusal as Refusal;
use rustix::fs::{NFS_SUPER_MAGIC, StatVfsMountFlags, StatxFlags};

const EXT4_SUPER_MAGIC: rustix::fs::FsWord = 0x0000_ef53;
const EXT4_CASEFOLD_FLAG: u32 = 0x4000_0000;

#[test]
fn the_read_only_mount_flag_constant_is_st_rdonly() {
    // The refusal laws use the same symbol as the predicate, so only this law
    // notices a dependency editing the constant. It does not cover how fstatvfs
    // passes kernel flags through, and no law uses a real read-only mount.
    assert_eq!(StatVfsMountFlags::RDONLY.bits(), 0x0001);
}

#[test]
fn writable_case_sensitive_ext4_is_admitted() {
    assert!(admit_linux_properties(EXT4_SUPER_MAGIC, StatVfsMountFlags::empty(), 0).is_ok());
}

#[test]
fn a_filesystem_other_than_ext4_is_refused_with_both_magics() {
    assert_refused(
        admit_linux_properties(NFS_SUPER_MAGIC, StatVfsMountFlags::empty(), 0),
        Refusal::Ext4Required {
            expected: i128::from(EXT4_SUPER_MAGIC),
            observed: i128::from(NFS_SUPER_MAGIC),
        },
    );
}

#[test]
fn a_read_only_ext4_mount_is_refused() {
    assert_refused(
        admit_linux_properties(EXT4_SUPER_MAGIC, StatVfsMountFlags::RDONLY, 0),
        Refusal::ReadOnlyMount,
    );
}

#[test]
fn a_case_folding_ext4_directory_is_refused_with_its_inode_flags() {
    assert_refused(
        admit_linux_properties(
            EXT4_SUPER_MAGIC,
            StatVfsMountFlags::empty(),
            EXT4_CASEFOLD_FLAG,
        ),
        Refusal::CaseFoldingDirectory {
            inode_flags: EXT4_CASEFOLD_FLAG,
        },
    );
}

#[test]
fn a_foreign_filesystem_is_reported_before_a_read_only_or_case_folding_one() {
    assert_refused(
        admit_linux_properties(
            NFS_SUPER_MAGIC,
            StatVfsMountFlags::RDONLY,
            EXT4_CASEFOLD_FLAG,
        ),
        Refusal::Ext4Required {
            expected: i128::from(EXT4_SUPER_MAGIC),
            observed: i128::from(NFS_SUPER_MAGIC),
        },
    );
}

#[test]
fn a_read_only_mount_is_reported_before_a_case_folding_directory() {
    assert_refused(
        admit_linux_properties(
            EXT4_SUPER_MAGIC,
            StatVfsMountFlags::RDONLY,
            EXT4_CASEFOLD_FLAG,
        ),
        Refusal::ReadOnlyMount,
    );
}

#[test]
fn a_statx_answer_without_the_mount_identity_refuses_with_both_masks() {
    let observed = StatxFlags::BASIC_STATS.bits();

    assert!(require_coordinate_fields(COORDINATE_FIELDS.bits()).is_ok());
    assert_refused(
        require_coordinate_fields(observed),
        Refusal::CoordinateUnobserved {
            required: COORDINATE_FIELDS.bits(),
            observed,
        },
    );
}

#[test]
fn directory_coordinate_uses_linux_device_and_mount() {
    let identity = linux_directory_coordinate(8, 1, 41);
    assert_eq!(identity.device(), rustix::fs::makedev(8, 1));
    assert_eq!(identity.mount(), 41);
}

/// Oracle: a caller recovers the exact refusal and its evidence by downcasting
/// the `io::Error` payload, never by reading its message.
fn assert_refused(result: io::Result<()>, expected: Refusal) {
    let observed = result.err().map(|error| {
        (
            error.kind(),
            error
                .get_ref()
                .and_then(|payload| payload.downcast_ref::<Refusal>())
                .copied(),
        )
    });
    assert_eq!(observed, Some((io::ErrorKind::Unsupported, Some(expected))));
}

#[test]
fn admission_covers_every_protocol_directory() {
    assert_eq!(
        PROTOCOL_DIRECTORIES,
        [
            "staging",
            "segments",
            "catalogs",
            "retention",
            "retention/roots",
            "retention/manifests",
            "gc",
            "recovery",
            "recovery/dispositions",
        ]
    );
}
