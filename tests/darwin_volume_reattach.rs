//! An initialized store survives its volume being detached and reattached.
//!
//! Size: large. Oracle: Darwin assigns `st_dev` per mount and reuses a freed number,
//! so the law mounts a second volume in the gap to force a new number, while the
//! root inode persists. It needs runner-owned disk images: one holding the scratch
//! root, named by `KEEP_TEST_REATTACH_IMAGE` and `KEEP_TEST_REATTACH_MOUNT`, and one
//! named by `KEEP_TEST_REATTACH_OCCUPIER` and `KEEP_TEST_REATTACH_OCCUPIER_MOUNT`.
//! It is inert otherwise. Portability means no record of the old number can matter;
//! this law keeps that true on a real renumbered volume.
//!
//! `st_dev` is the number of the volume's device node, and an attach takes the
//! lowest free numbers. The oracle therefore needs the scratch volume to hold the
//! lowest numbers when the law starts, as a volume attached once on a fresh runner
//! does. The law is not repeatable in place: its own run leaves the volume on higher
//! numbers with lower ones free, so in a second run the occupier takes those and the
//! volume gets its own number back. The failed assertion reports the occupier's
//! number to show which case occurred.
//!
//! The detach laws beside it state what the harness does when `hdiutil` refuses a
//! detach; `darwin_volume_reattach/volume_detach.rs` owns that protocol.

#![cfg(all(feature = "repository-tasks", target_os = "macos"))]

#[path = "darwin_volume_reattach/attachment_listing.rs"]
pub mod attachment_listing;
#[path = "darwin_volume_reattach/detach_refusal.rs"]
pub mod detach_refusal;
#[path = "darwin_volume_reattach/displayed_failure.rs"]
pub mod displayed_failure;
#[allow(dead_code, reason = "this law uses only the initialized-store fixture")]
#[path = "reader_fence_process/fixture.rs"]
pub mod fixture;
#[path = "darwin_volume_reattach/hdiutil_invocation.rs"]
pub mod hdiutil_invocation;
#[path = "darwin_volume_reattach/image_session.rs"]
pub mod image_session;
#[path = "darwin_volume_reattach/image_session_laws.rs"]
mod image_session_laws;
#[allow(
    dead_code,
    reason = "this law uses only the fixture's subset of the builder"
)]
#[path = "support/populated_store.rs"]
pub mod populated_store;
#[allow(dead_code, reason = "this law uses Drop cleanup")]
#[path = "segment_filesystem_stage/sandbox.rs"]
pub mod sandbox;
#[path = "darwin_volume_reattach/volume_detach.rs"]
pub mod volume_detach;
#[path = "darwin_volume_reattach/volume_detach_laws.rs"]
mod volume_detach_laws;

use std::{
    env,
    error::Error,
    ffi::OsString,
    fs,
    io::{self, Write},
    os::unix::fs::MetadataExt,
    path::Path,
    sync::{Mutex, MutexGuard, PoisonError},
};

use detach_refusal::EjectRefusal;
use displayed_failure::LawResult;
use keep::{
    CatalogRestartByteLimit, CatalogRestartPolicy, FilesystemRetentionSnapshot, ReaderAttemptLimit,
    SegmentReadPolicy,
};
use volume_detach::{EjectAttemptLimit, MountedImage};

/// Serializes every law that attaches or detaches an image. The renumbering oracle
/// needs no other attachment in its gap, and five laws share the occupier image. It
/// is held across `hdiutil` runs on purpose and is the only lock these laws take.
static IMAGE_ATTACHMENTS: Mutex<()> = Mutex::new(());

fn exclusive_attachments() -> MutexGuard<'static, ()> {
    IMAGE_ATTACHMENTS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// A runner-owned image and the directory it is mounted on.
struct RunnerImage {
    image: OsString,
    mount: OsString,
}

impl RunnerImage {
    /// The image the runner named, or `None` where the runner provides none.
    fn named(image: &str, mount: &str) -> Option<Self> {
        Some(Self {
            image: env::var_os(image)?,
            mount: env::var_os(mount)?,
        })
    }

    fn occupier() -> Option<Self> {
        Self::named(
            "KEEP_TEST_REATTACH_OCCUPIER",
            "KEEP_TEST_REATTACH_OCCUPIER_MOUNT",
        )
    }

    fn attach(&self) -> Result<(), hdiutil_invocation::HdiutilFailure> {
        hdiutil_invocation::run(&[
            "attach".as_ref(),
            "-nobrowse".as_ref(),
            "-mountpoint".as_ref(),
            &self.mount,
            &self.image,
        ])
    }

    fn mounted(&self) -> MountedImage<'_> {
        MountedImage {
            mount: Path::new(&self.mount),
            image: Path::new(&self.image),
        }
    }
}

/// Writes a survived eject refusal where a passing hosted run still shows it: the
/// test runner captures the print macros of a passing test, and not this stream.
fn report_eject_refusal(refusal: &EjectRefusal) {
    let _ = writeln!(io::stderr(), "darwin_volume_reattach: {refusal}");
}

fn load(root: &Path) -> Result<(), Box<dyn Error>> {
    let policy = CatalogRestartPolicy::new(
        SegmentReadPolicy::MAXIMUM,
        CatalogRestartByteLimit::new(1_048_576)?,
    );
    drop(FilesystemRetentionSnapshot::load(
        root,
        policy,
        ReaderAttemptLimit::DEFAULT,
        keep::StoreExpectation::NoExpectation,
    )?);
    Ok(())
}

#[test]
fn a_reattached_volume_reopens_its_store() -> LawResult {
    let (Some(volume), Some(occupier)) = (
        RunnerImage::named("KEEP_TEST_REATTACH_IMAGE", "KEEP_TEST_REATTACH_MOUNT"),
        RunnerImage::occupier(),
    ) else {
        return Ok(());
    };
    let _attachments = exclusive_attachments();
    image_session::require_detached(&occupier)?;
    let (store, writer) = fixture::initialized("darwin-reattach")?;
    // The writer and the snapshot have no close; dropping them closes every
    // descriptor they hold on the volume before the detach asks for it.
    drop(writer);
    load(store.path())?;
    let before = fs::metadata(store.path())?;

    volume_detach::detach(
        volume.mounted(),
        EjectAttemptLimit::LAW,
        &mut report_eject_refusal,
    )?;
    // The body returns what it observed; the assertions follow the release of the
    // occupier, so a failed one leaves nothing attached for the next law.
    let (after, gap_number, reopened) = image_session::with_attached(&occupier, || {
        volume.attach()?;
        let after = fs::metadata(store.path())?;
        let gap_number = fs::metadata(&occupier.mount)?.dev();
        Ok((after, gap_number, load(store.path())))
    })?;

    assert_ne!(
        before.dev(),
        after.dev(),
        "the volume kept its device number; the occupier holds {gap_number}"
    );
    assert_eq!(before.ino(), after.ino());
    Ok(reopened?)
}
