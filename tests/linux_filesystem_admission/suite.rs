//! This module owns the two laws and their fixture imports.

use std::error::Error;
use std::fs;
use std::io::{self, Write as _};
use std::path::Path;

use keep::{
    FilesystemProfileRefusal as Refusal, FilesystemRecoveryAdmission,
    FilesystemRecoveryInventoryReader, FilesystemRetentionSnapshot, FilesystemStoreAdmission,
    ReaderAttemptLimit, StoreExpectation,
};
use rustix::fs::{IFlags, ioctl_getflags, ioctl_setflags};

#[path = "../golden_file_worldline/durable_fixture.rs"]
#[allow(
    dead_code,
    reason = "these laws use complete stores; golden laws cover partial-record construction"
)]
mod durable_fixture;
#[path = "../segment_filesystem_stage/sandbox.rs"]
mod durable_sandbox;
#[path = "../support/populated_store.rs"]
#[allow(
    dead_code,
    reason = "each consumer uses a subset of the shared builder; none reads every receipt"
)]
mod populated_store;

use durable_sandbox::TestDirectory;

type TestResult<T> = Result<T, Box<dyn Error>>;
type Outcome = (&'static str, TestResult<()>);

/// Opens the store at `root` on every route that reopens one.
fn reopen_on_every_route(root: &Path) -> TestResult<[Outcome; 4]> {
    let policy = durable_fixture::policy()?;
    let expectation = StoreExpectation::NoExpectation;
    // Each authority is released before the next route asks for it.
    Ok([
        (
            "writer",
            FilesystemStoreAdmission::reopen(root, expectation)
                .map(drop)
                .map_err(Into::into),
        ),
        (
            "recovery",
            FilesystemRecoveryAdmission::reopen(root)
                .map(drop)
                .map_err(Into::into),
        ),
        (
            "recovery inventory",
            FilesystemRecoveryInventoryReader::open(root)
                .map(drop)
                .map_err(Into::into),
        ),
        (
            "reader",
            FilesystemRetentionSnapshot::load(
                root,
                policy,
                ReaderAttemptLimit::DEFAULT,
                expectation,
            )
            .map(drop)
            .map_err(Into::into),
        ),
    ])
}

/// The profile refusal in an error's chain, through the payloads of I/O errors.
fn profile_refusal(error: &(dyn Error + 'static)) -> Option<Refusal> {
    let mut next = Some(error);
    while let Some(error) = next {
        if let Some(refusal) = error.downcast_ref::<Refusal>() {
            return Some(*refusal);
        }
        let payload = error
            .downcast_ref::<io::Error>()
            .and_then(io::Error::get_ref)
            .map(|payload| -> &(dyn Error + 'static) { payload });
        next = payload.or_else(|| error.source());
    }
    None
}

/// Prints the kernel, so a run is evidence for that kernel only.
fn report_kernel() -> io::Result<()> {
    let release = fs::read_to_string("/proc/sys/kernel/osrelease")?;
    writeln!(io::stdout(), "kernel: {}", release.trim())
}

#[test]
#[ignore = "needs a supported filesystem below KEEP_TEST_SCRATCH_ROOT"]
fn a_supported_filesystem_is_admitted_on_every_route() -> TestResult<()> {
    report_kernel()?;
    // The builder initializes and reopens through the platform profile.
    let sandbox = durable_fixture::build("supported", &[b"one retained content"])?;

    for (route, outcome) in reopen_on_every_route(sandbox.path())? {
        assert!(outcome.is_ok(), "{route}: {outcome:?}");
    }
    Ok(sandbox.remove()?)
}

#[test]
#[ignore = "needs an unsupported ext filesystem below KEEP_TEST_SCRATCH_ROOT"]
fn an_ext_filesystem_other_than_the_ext4_profile_is_refused_on_every_route() -> TestResult<()> {
    report_kernel()?;
    let sandbox = TestDirectory::create("unsupported")?;
    let fresh = sandbox.path().join("fresh");
    let existing = sandbox.path().join("existing");
    fs::create_dir(&fresh)?;
    fs::create_dir(&existing)?;
    drop(FilesystemStoreAdmission::initialize_unchecked_for_repository_tasks(&existing)?);

    let initialized = (
        "initialization",
        FilesystemStoreAdmission::initialize(&fresh)
            .map(drop)
            .map_err(Into::into),
    );
    let reopened = reopen_on_every_route(&existing)?;
    for (route, outcome) in std::iter::once(initialized).chain(reopened) {
        let Err(error) = outcome else {
            return Err(format!("{route} admitted the filesystem").into());
        };
        let refusal = profile_refusal(error.as_ref());
        writeln!(io::stdout(), "{route}: {refusal:?}")?;
        assert!(
            matches!(
                refusal,
                Some(
                    Refusal::Ext4ExtentsNotObserved { .. }
                        | Refusal::Ext4JournalNotInUse
                        | Refusal::Ext4JournalUnobserved { .. }
                )
            ),
            "{route}: {error:?}"
        );
    }
    assert_eq!(fs::read_dir(&fresh)?.count(), 0);
    Ok(sandbox.remove()?)
}

/// Clears the extents flag of `directory` and of every directory below it, and
/// copies the tree to `copy`, whose directories are new.
fn clear_extents_and_copy(directory: &Path, copy: &Path) -> TestResult<()> {
    /// `EXT4_EXTENTS_FL`, which `rustix` has no name for.
    const EXTENTS: IFlags = IFlags::from_bits_retain(0x0008_0000);

    let file = fs::File::open(directory)?;
    let flags = ioctl_getflags(&file)?;
    assert!(
        flags.contains(EXTENTS),
        "{} has no extents flag",
        directory.display()
    );
    ioctl_setflags(&file, flags.difference(EXTENTS))?;
    assert!(!ioctl_getflags(&file)?.contains(EXTENTS));

    fs::create_dir(copy)?;
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let destination = copy.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            clear_extents_and_copy(&entry.path(), &destination)?;
        } else {
            fs::copy(entry.path(), destination)?;
        }
    }
    Ok(())
}

/// A filesystem upgraded from ext3 keeps its old directories, which have no
/// extents flag. Nothing tells them from directories on ext3, so a store in them
/// is refused, and a copy in new directories on the same filesystem is admitted.
#[test]
#[ignore = "needs ext4 below KEEP_TEST_SCRATCH_ROOT"]
fn a_store_in_directories_from_before_an_upgrade_is_refused_and_its_copy_admitted() -> TestResult<()>
{
    report_kernel()?;
    let sandbox = durable_fixture::build("upgraded", &[b"one retained content"])?;
    let copies = TestDirectory::create("upgraded-copy")?;
    let copy = copies.path().join("store");
    clear_extents_and_copy(sandbox.path(), &copy)?;

    for (route, outcome) in reopen_on_every_route(sandbox.path())? {
        let Err(error) = outcome else {
            return Err(format!("{route} admitted the store").into());
        };
        let refusal = profile_refusal(error.as_ref());
        writeln!(io::stdout(), "{route}: {refusal:?}")?;
        assert!(
            matches!(refusal, Some(Refusal::Ext4ExtentsNotObserved { .. })),
            "{route}: {error:?}"
        );
    }
    for (route, outcome) in reopen_on_every_route(&copy)? {
        assert!(outcome.is_ok(), "{route}: {outcome:?}");
    }
    copies.remove()?;
    Ok(sandbox.remove()?)
}
