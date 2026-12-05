//! These laws own the macOS profile predicate: which observed mount
//! properties are admitted, and which single requirement a refusal names.
//! Size: small (pure function). Oracle: Darwin's `sys/mount.h` flag values
//! (`MNT_RDONLY` 0x1, `MNT_LOCAL` 0x1000) and the `statfs` type name, stated
//! here independently of the adapter's constants. No law here uses a real
//! foreign, read-only or remote mount.
//! Delete only when macOS admission stops returning `io::Error`.

use std::io;

use super::admit_darwin_properties;
use crate::adapters::filesystem_profile_refusal::FilesystemProfileRefusal as Refusal;

const MNT_RDONLY: u32 = 0x0000_0001;
const MNT_LOCAL: u32 = 0x0000_1000;
const APFS: [u8; 16] = *b"apfs\0\0\0\0\0\0\0\0\0\0\0\0";
const HFS: [u8; 16] = *b"hfs\0\0\0\0\0\0\0\0\0\0\0\0\0";

/// The outer kind a caller sees, and the typed payload it can downcast.
type Observed = (Option<io::ErrorKind>, Option<Refusal>);

fn refusal(result: io::Result<()>) -> Observed {
    let Err(error) = result else {
        return (None, None);
    };
    let payload = error
        .get_ref()
        .and_then(|payload| payload.downcast_ref::<Refusal>())
        .copied();
    (Some(error.kind()), payload)
}

const fn refused(expected: Refusal) -> Observed {
    (Some(io::ErrorKind::Unsupported), Some(expected))
}

#[test]
fn a_writable_local_apfs_mount_is_admitted() {
    assert_eq!(
        refusal(admit_darwin_properties(APFS, MNT_LOCAL)),
        (None, None)
    );
}

#[test]
fn a_filesystem_other_than_apfs_is_refused_with_its_type_name() {
    assert_eq!(
        refusal(admit_darwin_properties(HFS, MNT_LOCAL)),
        refused(Refusal::ApfsRequired { observed: HFS })
    );
}

#[test]
fn a_type_name_that_only_begins_with_apfs_is_refused() {
    let longer = *b"apfsx\0\0\0\0\0\0\0\0\0\0\0";

    assert_eq!(
        refusal(admit_darwin_properties(longer, MNT_LOCAL)),
        refused(Refusal::ApfsRequired { observed: longer })
    );
}

#[test]
fn a_read_only_apfs_mount_is_refused() {
    assert_eq!(
        refusal(admit_darwin_properties(APFS, MNT_LOCAL | MNT_RDONLY)),
        refused(Refusal::ReadOnlyMount)
    );
}

#[test]
fn an_apfs_mount_that_is_not_local_is_refused() {
    assert_eq!(
        refusal(admit_darwin_properties(APFS, 0)),
        refused(Refusal::RemoteMount)
    );
}

#[test]
fn a_foreign_filesystem_is_reported_before_a_read_only_or_remote_mount() {
    assert_eq!(
        refusal(admit_darwin_properties(HFS, MNT_RDONLY)),
        refused(Refusal::ApfsRequired { observed: HFS })
    );
}

#[test]
fn a_read_only_mount_is_reported_before_a_remote_mount() {
    assert_eq!(
        refusal(admit_darwin_properties(APFS, MNT_RDONLY)),
        refused(Refusal::ReadOnlyMount)
    );
}
