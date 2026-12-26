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
