//! These laws own runtime recovery of typed filesystem-operation refusals.
//! Size: small to medium (owned filesystem). Oracle: callers recover the exact
//! refusal and evidence by downcasting the `io::Error` payload.
//! Delete only when these ports stop returning `io::Error`.

use std::error::Error;
use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use crate::adapters::filesystem_directory::FilesystemDirectory as Dir;
use cap_std::ambient_authority;

use super::FilesystemOperationRefusal as Refusal;
use crate::adapters::filesystem_recovery_inventory_scan::{count_entries, read_entry_names};
use crate::adapters::filesystem_recovery_namespace::PinnedRecoveryDirectory;
use crate::adapters::filesystem_test_sandbox::TestDirectory;
use crate::adapters::sync_capable_directory;
use crate::adapters::{
    FilesystemEntryIdentity, FilesystemEntryKind, RecoveryInventoryError, RecoveryInventoryLimit,
    RecoveryNamespace,
};

fn operation_refusal<T>(result: io::Result<T>) -> Option<(io::ErrorKind, Refusal)> {
    let error = result.err()?;
    let refusal = error
        .get_ref()
        .and_then(|source| source.downcast_ref::<Refusal>())
        .copied()?;
    Some((error.kind(), refusal))
}

fn inventory_refusal<T>(
    result: Result<T, RecoveryInventoryError>,
) -> Option<(io::ErrorKind, Refusal)> {
    match result.err()? {
        RecoveryInventoryError::Io { source, .. } => operation_refusal::<()>(Err(source)),
        _ => None,
    }
}

fn identity(path: &Path) -> io::Result<FilesystemEntryIdentity> {
    let metadata = fs::symlink_metadata(path)?;
    Ok(FilesystemEntryIdentity::new(metadata.dev(), metadata.ino()))
}

#[test]
fn recovery_counts_above_the_protocol_maximum_refuse_with_both_bounds() -> Result<(), Box<dyn Error>>
{
    let sandbox = TestDirectory::create("operation-refusal-inventory-limit")?;
    let directory = Dir::open_ambient_dir(sandbox.path(), ambient_authority())?;
    let maximum = RecoveryInventoryLimit::PROTOCOL_MAXIMUM;
    let observed = maximum
        .checked_add(1)
        .ok_or("protocol maximum has no successor")?;
    let refused = Some((
        io::ErrorKind::InvalidInput,
        Refusal::InventoryLimit { maximum, observed },
    ));

    assert_eq!(
        operation_refusal(count_entries(&directory, observed)),
        refused
    );
    assert_eq!(
        operation_refusal(read_entry_names(&directory, observed)),
        refused
    );
    sandbox.remove()?;
    Ok(())
}

#[test]
fn a_replaced_pinned_recovery_namespace_refuses_with_both_identities() -> Result<(), Box<dyn Error>>
{
    let sandbox = TestDirectory::create("operation-refusal-recovery-identity")?;
    let staging = sandbox.path().join("staging");
    fs::create_dir(&staging)?;
    let root = Dir::open_ambient_dir(sandbox.path(), ambient_authority())?;
    let pinned = PinnedRecoveryDirectory::open(&root, RecoveryNamespace::Staging, "staging")?;
    let expected = identity(&staging)?;
    fs::rename(&staging, sandbox.path().join("displaced"))?;
    fs::create_dir(&staging)?;
    let observed = identity(&staging)?;

    assert_eq!(
        inventory_refusal(pinned.verify(&root)),
        Some((
            io::ErrorKind::InvalidData,
            Refusal::IdentityChanged { expected, observed }
        ))
    );

    fs::remove_dir(&staging)?;
    fs::write(&staging, [])?;
    assert_eq!(
        inventory_refusal(pinned.verify(&root)),
        Some((
            io::ErrorKind::InvalidData,
            Refusal::DirectoryRequired {
                observed: FilesystemEntryKind::File
            }
        ))
    );
    drop(pinned);
    sandbox.remove()?;
    Ok(())
}

#[test]
fn a_sync_target_that_is_a_file_refuses_with_its_observed_kind() -> Result<(), Box<dyn Error>> {
    let sandbox = TestDirectory::create("operation-refusal-sync-target")?;
    fs::write(sandbox.path().join("staging"), [])?;
    let root = Dir::open_ambient_dir(sandbox.path(), ambient_authority())?;

    assert_eq!(
        operation_refusal(sync_capable_directory::open(&root, "staging")),
        Some((
            io::ErrorKind::NotADirectory,
            Refusal::SyncTargetNotDirectory {
                observed: FilesystemEntryKind::File
            }
        ))
    );
    sandbox.remove()?;
    Ok(())
}

#[test]
fn a_protocol_entry_name_of_several_components_refuses_before_any_lookup()
-> Result<(), Box<dyn Error>> {
    let sandbox = TestDirectory::create("operation-refusal-entry-name")?;
    fs::create_dir(sandbox.path().join("staging"))?;
    fs::write(sandbox.path().join("staging/current.seg"), [])?;
    let root = Dir::open_ambient_dir(sandbox.path(), ambient_authority())?;
    let refused = Some((
        io::ErrorKind::InvalidInput,
        Refusal::EntryNameNotOneComponent,
    ));

    // The nested entry exists, so only the name law can refuse this lookup.
    assert_eq!(
        operation_refusal(root.symlink_metadata("staging/current.seg")),
        refused
    );
    assert_eq!(operation_refusal(root.symlink_metadata("..")), refused);
    sandbox.remove()?;
    Ok(())
}
