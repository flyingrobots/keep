//! A respelled protocol name refuses with a nameable spelling mismatch.
//!
//! Size: medium. Oracle: a case-only rename leaves every byte intact, so on a
//! case-folding volume the lookup of `FORMAT` resolves `format` and only the
//! exact-spelling check can refuse it; the expected name is the constant the
//! store format specifies. On case-sensitive APFS the lookup resolves nothing,
//! so the store has no `FORMAT` and refuses as `MissingFormatMarker`. macOS only: no other admitted
//! platform folds case. Delete when a shared platform corpus subsumes it.

use std::error::Error;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

use keep::{
    EntrySpellingMismatch, FilesystemNamespaceRefusal, FilesystemStoreAdmission,
    FilesystemStoreAdmissionError, StoreExpectation,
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

    let FilesystemStoreAdmissionError::Namespace { source } = &refused else {
        return Err(format!("expected a namespace refusal, observed {refused:?}").into());
    };
    assert_eq!(source.kind(), ErrorKind::InvalidData);
    let payload = source.get_ref();
    if folds {
        assert_eq!(
            payload
                .and_then(|payload| payload.downcast_ref::<EntrySpellingMismatch>())
                .map(EntrySpellingMismatch::expected),
            Some("FORMAT".as_ref()),
            "expected the spelling mismatch for FORMAT, observed {source:?}"
        );
    } else {
        assert_eq!(
            payload.and_then(|payload| payload.downcast_ref::<FilesystemNamespaceRefusal>()),
            Some(&FilesystemNamespaceRefusal::MissingFormatMarker),
            "expected the absent-marker refusal, observed {source:?}"
        );
    }
    Ok(())
}
