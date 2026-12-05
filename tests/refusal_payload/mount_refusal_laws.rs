//! A protocol directory on another volume refuses with a nameable mount refusal.
//!
//! Size: large. The law creates one 16 MiB sparse APFS image with `hdiutil`
//! and attaches it over the store's `staging` directory, which needs no
//! privilege on macOS. Oracle: the platform contract's single-device rule;
//! the expected and observed device numbers are read independently with
//! `stat`. Linux has no such law: mounting a second ext4 filesystem needs
//! root, and a `tmpfs` child is refused by the profile before the device
//! comparison. Delete when a shared platform corpus provokes this refusal.

use std::error::Error;
use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use keep::{
    FilesystemMountRefusal, FilesystemStoreAdmission, FilesystemStoreAdmissionError,
    StoreExpectation,
};

use super::durable_sandbox::TestDirectory;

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
        // Nothing can be reported from here; a volume left attached makes the
        // sandbox removal that follows fail visibly.
        let _detached = Command::new(HDIUTIL)
            .args(["detach", "-force"])
            .arg(&self.mount)
            .output();
    }
}

#[test]
fn a_protocol_directory_on_another_volume_refuses_with_both_device_numbers()
-> Result<(), Box<dyn Error>> {
    let sandbox = TestDirectory::create("refusal-payload-mount")?;
    let store = sandbox.path().join("store");
    fs::create_dir(&store)?;
    drop(FilesystemStoreAdmission::initialize(&store)?);
    let staging = store.join("staging");
    let _volume = AttachedVolume::create(&sandbox.path().join("volume.sparseimage"), &staging)?;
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
