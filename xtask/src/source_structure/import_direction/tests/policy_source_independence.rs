//! This module owns the law that a change to checked source that is not a
//! policy input leaves the policy digest unchanged (#282, acceptance
//! criterion 3).
//!
//! Subject: tool behavior. The law builds a scratch Git repository holding
//! the checkout's own `src/lib.rs`, `src/layout/mod.rs` and numbered decision
//! records, computes the digest through [`policy_of`], the same path the
//! live-policy law takes over the checkout, adds a comment to
//! `src/layout/mod.rs`, and computes it again over the same repository.
//!
//! Oracle: relational (the two digests are equal) and specified (both equal
//! the committed `b3sum` golden value). Two controls keep the law from
//! passing vacuously: the edited bytes must differ from the originals, and
//! the repository inventory that [`policy_of`] reads must list the edited
//! file both times, so the edit is visible to the reader the policy is
//! built through.
//!
//! Calibration: with `policy_of` temporarily changed to fold the byte length
//! of `src/layout/mod.rs` into the mechanism identifier, so that the policy
//! read checked source, this law failed with two different digests. That
//! break was reverted before commit.

use std::error::Error;
use std::fs;
use std::io::Write;
use std::path::Path;

use super::witness_policy::{COMMITTED_DIGEST, checkout, policy_of};
use crate::repository_file::RepositoryRoot;
use crate::repository_fixture::run_git;
use crate::source_structure::source_inventory;
use crate::test_directory::TestDirectory;

/// The non-policy source the law edits.
const LAYOUT: &str = "src/layout/mod.rs";
/// The comment the law appends. It changes no item, import or module.
const COMMENT: &[u8] = b"\n// A comment that decides nothing about import direction.\n";

/// Copies one checkout file to the same relative path under `root`.
fn copy_from_checkout(root: &Path, relative: &Path) -> Result<(), Box<dyn Error>> {
    let destination = root.join(relative);
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::copy(checkout()?.join(relative), destination)?;
    Ok(())
}

/// A Git repository with the checkout's crate root, layout module and
/// numbered decision records.
fn scratch_repository(root: &Path) -> Result<(), Box<dyn Error>> {
    run_git(root, &["init", "--quiet"])?;
    copy_from_checkout(root, Path::new("src/lib.rs"))?;
    copy_from_checkout(root, Path::new(LAYOUT))?;
    for record in fs::read_dir(checkout()?.join("docs/adr"))? {
        let record = record?.path();
        let relative = record.strip_prefix(checkout()?)?;
        copy_from_checkout(root, relative)?;
    }
    Ok(())
}

/// Whether the inventory the policy is read through lists the layout module.
fn inventory_lists_layout(root: &Path) -> Result<bool, Box<dyn Error>> {
    let source_root = RepositoryRoot::open(root)?;
    let inventory = source_inventory::collect(&source_root.process_directory()?)?;
    Ok(inventory
        .modules
        .iter()
        .any(|module| module.as_str() == LAYOUT))
}

#[test]
fn a_comment_in_src_layout_leaves_the_policy_digest_unchanged() -> Result<(), Box<dyn Error>> {
    let scratch = TestDirectory::create("witness-policy-source")?;
    let root = scratch.path();
    scratch_repository(root)?;
    let original = fs::read(root.join(LAYOUT))?;
    assert!(
        inventory_lists_layout(root)?,
        "the inventory lists {LAYOUT}"
    );
    let before = policy_of(root)?;

    fs::OpenOptions::new()
        .append(true)
        .open(root.join(LAYOUT))?
        .write_all(COMMENT)?;
    assert_ne!(
        fs::read(root.join(LAYOUT))?,
        original,
        "the comment was written"
    );
    assert!(
        inventory_lists_layout(root)?,
        "the inventory still lists {LAYOUT}"
    );
    let after = policy_of(root)?;

    assert_eq!(after.digest(), before.digest());
    assert_eq!(
        before.digest().as_hex(),
        COMMITTED_DIGEST.trim_end_matches('\n')
    );
    scratch.close()?;
    Ok(())
}
