//! A respelled protocol name refuses with a nameable spelling mismatch.
//!
//! Size: medium. Oracle: a case-only rename leaves every byte intact, so on a
//! case-folding volume the lookup of `FORMAT` resolves `format` and only the
//! exact-spelling check can refuse it; the expected name is the constant the
//! store format specifies. On case-sensitive APFS the lookup resolves nothing
//! and no spelling mismatch exists to report. macOS only: no other admitted
//! platform folds case. Delete when a shared platform corpus subsumes it.

use std::error::Error;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

use keep::{
    EntrySpellingMismatch, FilesystemStoreAdmission, FilesystemStoreAdmissionError,
    StoreExpectation,
};

use super::durable_sandbox::TestDirectory;

/// Observes this run's volume, so one law states both APFS naming variants. A
/// runner that names the variant it selected fails here if it got the other one.
fn folds_case(root: &Path) -> io::Result<bool> {
    fs::write(root.join("variant-probe"), [])?;
    let folds = root.join("VARIANT-PROBE").try_exists()?;
    fs::remove_file(root.join("variant-probe"))?;
    match std::env::var("KEEP_TEST_EXPECT_APFS_VARIANT").as_deref() {
        Ok("default") => assert!(folds, "expected default APFS"),
        Ok("case-sensitive") => assert!(!folds, "expected case-sensitive APFS"),
        _ => {}
    }
    Ok(folds)
}

#[test]
fn a_respelled_format_marker_refuses_with_the_exact_name_it_expected() -> Result<(), Box<dyn Error>>
{
    let sandbox = TestDirectory::create("refusal-payload-spelling")?;
    let folds = folds_case(sandbox.path())?;
    let store = sandbox.path().join("store");
    fs::create_dir(&store)?;
    drop(FilesystemStoreAdmission::initialize(&store)?);
    fs::rename(store.join("FORMAT"), store.join("format"))?;

    let refused = FilesystemStoreAdmission::reopen(&store, StoreExpectation::NoExpectation)
        .err()
        .ok_or("a respelled format marker was admitted")?;

    let mismatch = match &refused {
        FilesystemStoreAdmissionError::Namespace { source }
            if source.kind() == ErrorKind::InvalidData =>
        {
            source
                .get_ref()
                .and_then(|payload| payload.downcast_ref::<EntrySpellingMismatch>())
        }
        _ => None,
    };
    let expected = folds.then_some("FORMAT".as_ref());
    assert_eq!(
        mismatch.map(EntrySpellingMismatch::expected),
        expected,
        "case folding {folds}: observed {refused:?}"
    );
    Ok(())
}
