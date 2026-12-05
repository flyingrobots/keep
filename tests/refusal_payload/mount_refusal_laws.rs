//! A protocol directory on another volume refuses with a nameable mount refusal.
//!
//! Size: large. The law creates one 16 MiB sparse APFS image with `hdiutil`
//! and attaches it over the store's `staging` directory, which needs no
//! privilege on macOS. Oracle: the platform contract's single-device rule;
//! the expected and observed device numbers are read independently with
//! `stat`. Linux has no such law: mounting a second ext4 filesystem needs
//! root, and a `tmpfs` child is refused by the profile before the device
//! comparison. Delete when a shared platform corpus provokes this refusal.
//!
//! The store lives under Cargo's scratch directory, whatever
//! `KEEP_TEST_SCRATCH_ROOT` selects. The runner's case-sensitive scratch root
//! is itself an attached image, and macOS refuses an unprivileged attach
//! inside one with "Permission denied". The device comparison does not
//! depend on the APFS naming variant.

use std::error::Error;
use std::fs;
use std::io::{self, ErrorKind};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use keep::{
    FilesystemMountRefusal, FilesystemStoreAdmission, FilesystemStoreAdmissionError,
    StoreExpectation,
};

const HDIUTIL: &str = "/usr/bin/hdiutil";

fn hdiutil(command: &mut Command) -> Result<(), Box<dyn Error>> {
    let output = command.output()?;
    if output.status.success() {
        return Ok(());
    }
    Err(format!(
        "hdiutil failed: {}",
        String::from_utf8_lossy(&output.stderr)
    )
    .into())
}

/// A scratch directory beside Cargo's build output, removed when the law ends.
struct TargetScratch {
    path: PathBuf,
}

impl TargetScratch {
    fn create(name: &str) -> io::Result<Self> {
        let path = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("keep-{name}-{}", std::process::id()));
        match fs::remove_dir_all(&path) {
            Ok(()) => {}
            Err(source) if source.kind() == ErrorKind::NotFound => {}
            Err(source) => return Err(source),
        }
        fs::create_dir_all(&path)?;
        Ok(Self { path })
    }
}

impl Drop for TargetScratch {
    fn drop(&mut self) {
        // Nothing can be reported from here. The path carries the process
        // id, so a later run uses another directory and is not affected by
        // what this leaves. After a hard kill neither drop runs: the image
        // stays attached until someone detaches it.
        let _removed = fs::remove_dir_all(&self.path);
    }
}

/// One attached disk image, detached when the law ends however it ends.
struct AttachedVolume {
    mount: PathBuf,
}

impl AttachedVolume {
    fn create(image: &Path, mount: &Path) -> Result<Self, Box<dyn Error>> {
        hdiutil(
            Command::new(HDIUTIL)
                .args(["create", "-size", "16m", "-type", "SPARSE", "-fs", "APFS"])
                .args(["-volname", "keep-refusal-payload"])
                .arg(image),
        )?;
        hdiutil(
            Command::new(HDIUTIL)
                .args(["attach", "-nobrowse", "-mountpoint"])
                .arg(mount)
                .arg(image),
        )?;
        Ok(Self {
            mount: mount.to_owned(),
        })
    }
}

impl Drop for AttachedVolume {
    fn drop(&mut self) {
        // Nothing can be reported from here.
        let _detached = Command::new(HDIUTIL)
            .args(["detach", "-force"])
            .arg(&self.mount)
            .output();
    }
}

#[test]
fn a_protocol_directory_on_another_volume_refuses_with_both_device_numbers()
-> Result<(), Box<dyn Error>> {
    let scratch = TargetScratch::create("refusal-payload-mount")?;
    let store = scratch.path.join("store");
    fs::create_dir(&store)?;
    drop(FilesystemStoreAdmission::initialize(&store)?);
    let staging = store.join("staging");
    let _volume = AttachedVolume::create(&scratch.path.join("volume.sparseimage"), &staging)?;
    let expected = fs::metadata(&store)?.dev();
    let observed = fs::metadata(&staging)?.dev();
    assert_ne!(expected, observed, "the image shares the store's device");

    let refused = FilesystemStoreAdmission::reopen(&store, StoreExpectation::NoExpectation)
        .err()
        .ok_or("a store spanning two volumes was admitted")?;

    let FilesystemStoreAdmissionError::Platform { source } = &refused else {
        return Err(format!("expected a platform refusal, observed {refused:?}").into());
    };
    assert_eq!(source.kind(), ErrorKind::Unsupported);
    assert_eq!(
        source
            .get_ref()
            .and_then(|payload| payload.downcast_ref::<FilesystemMountRefusal>()),
        Some(&FilesystemMountRefusal::Device { expected, observed }),
        "expected the device refusal with both numbers, observed {source:?}"
    );
    Ok(())
}
