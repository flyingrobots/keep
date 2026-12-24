//! The wrapper on real descriptors: every failure is the kernel's own, and one
//! filesystem gives one answer.
//!
//! What the words say on ext2, ext3 and ext4 is shown by Keep's
//! `linux_filesystem_admission` laws on provisioned filesystems.
#![cfg(target_os = "linux")]

use std::fs::{self, File};
use std::io;
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::Path;

use ext4_feature_request::{Ext4Features, read_features};

const ENOTTY: i32 = 25;
const EBADF: i32 = 9;
const O_PATH: i32 = 0o10_000_000;

/// The words, or the error code.
fn answer(file: &File) -> Result<Ext4Features, Option<i32>> {
    read_features(file).map_err(|error| error.raw_os_error())
}

#[test]
fn a_filesystem_without_the_request_answers_that_it_is_unknown() -> io::Result<()> {
    assert_eq!(answer(&File::open("/proc")?), Err(Some(ENOTTY)));
    Ok(())
}

#[test]
fn a_descriptor_that_allows_no_request_fails_otherwise() -> io::Result<()> {
    let path_only = File::options()
        .read(true)
        .custom_flags(O_PATH)
        .open("/proc")?;

    assert_eq!(answer(&path_only), Err(Some(EBADF)));
    Ok(())
}

/// Property: the answer belongs to the filesystem and not to the descriptor.
/// Every kind of descriptor on Cargo's scratch directory agrees, whatever
/// filesystem that is, and repeating the request changes nothing.
#[test]
fn every_descriptor_of_one_filesystem_gives_the_same_answer() -> io::Result<()> {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let path = root.join(format!("features-{}", std::process::id()));
    let written = File::create(&path)?;
    let descriptors = [
        File::open(root)?,
        File::open(&path)?,
        File::options().append(true).open(&path)?,
        written.try_clone()?,
        written,
    ];
    let answers: Vec<_> = (0..200)
        .flat_map(|_| descriptors.iter().map(answer))
        .collect();
    fs::remove_file(&path)?;

    assert!(answers.windows(2).all(|pair| pair.first() == pair.last()));
    Ok(())
}
