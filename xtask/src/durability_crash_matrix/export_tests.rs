//! This module owns CLI contract tests for isolated retention attempts.

use super::{DurabilityCrashMatrixError, run};
use crate::test_directory::TestDirectory;
use std::ffi::OsString;
use std::io;

#[test]
fn export_never_reuses_an_existing_run() -> io::Result<()> {
    let directory = TestDirectory::create("retention-attempt")?;
    let args = [
        OsString::from("--sequence"),
        OsString::from("retention"),
        OsString::from("--export"),
        directory.path().as_os_str().to_owned(),
    ];
    let result = run(directory.path(), args.into_iter());
    assert!(
        matches!(&result, Err(DurabilityCrashMatrixError::Io { source, .. })
            if source.kind() == io::ErrorKind::AlreadyExists),
        "expected refusal to overwrite an attempt, got {result:?}"
    );
    directory.close()
}

#[test]
fn retention_collection_rejects_an_unbound_or_missing_outer_report() -> io::Result<()> {
    let directory = TestDirectory::create("no-launcher-record")?;
    let args = [
        OsString::from("--sequence"),
        OsString::from("retention"),
        OsString::from("--collect"),
        directory.path().as_os_str().to_owned(),
    ];
    let result = run(directory.path(), args.into_iter());
    assert!(
        matches!(&result,Err(DurabilityCrashMatrixError::Io{source,..}) if source.kind()==io::ErrorKind::NotFound),
        "expected missing post-run evidence, got {result:?}"
    );
    directory.close()
}

#[test]
fn evidence_usage_separates_retention_from_plain_sequence_selection() {
    let args = ["--sequence", "head", "--freeze-plan", "plan.json"].map(OsString::from);
    let result = run(std::path::Path::new("."), args.into_iter());
    assert!(matches!(result, Err(DurabilityCrashMatrixError::Usage)));
    let usage = DurabilityCrashMatrixError::Usage.to_string();
    assert!(
        usage.contains("initialization> | --sequence retention [--export"),
        "{usage}"
    );
}
