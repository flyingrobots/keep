//! This module owns laws for admitting Cargo's artifact report.

use std::path::Path;

use super::{TestExecutableRefusal, reported_executable};

/// Abridged from `cargo test --no-run --message-format=json` output: a
/// dependency artifact, the ordinary binary, the test executable and the
/// closing message.
const DEPENDENCY: &str = r#"{"reason":"compiler-artifact","target":{"kind":["lib"],"name":"keep"},"profile":{"test":false},"executable":null}"#;
const ORDINARY_BINARY: &str = r#"{"reason":"compiler-artifact","target":{"kind":["bin"],"name":"xtask"},"profile":{"test":false},"executable":"/target/debug/xtask"}"#;
const TEST_EXECUTABLE: &str = r#"{"reason":"compiler-artifact","target":{"kind":["bin"],"name":"xtask"},"profile":{"test":true},"executable":"/target/debug/deps/xtask-0123"}"#;
const OTHER_TEST_EXECUTABLE: &str = r#"{"reason":"compiler-artifact","target":{"kind":["bin"],"name":"xtask"},"profile":{"test":true},"executable":"/target/debug/deps/xtask-4567"}"#;
const FINISHED: &str = r#"{"reason":"build-finished","success":true}"#;

fn report(lines: &[&str]) -> Vec<u8> {
    let mut report = lines.join("\n").into_bytes();
    report.push(b'\n');
    report
}

#[test]
fn the_one_test_executable_of_the_target_is_selected() {
    let report = report(&[DEPENDENCY, ORDINARY_BINARY, TEST_EXECUTABLE, FINISHED]);

    assert!(matches!(
        reported_executable(&report, "xtask"),
        Ok(executable) if executable == Path::new("/target/debug/deps/xtask-0123")
    ));
}

#[test]
fn a_report_without_a_test_executable_is_refused() {
    let report = report(&[DEPENDENCY, ORDINARY_BINARY, FINISHED]);

    assert!(matches!(
        reported_executable(&report, "xtask"),
        Err(TestExecutableRefusal::Missing { target }) if target == "xtask"
    ));
}

#[test]
fn a_report_with_two_test_executables_is_refused() {
    let report = report(&[TEST_EXECUTABLE, OTHER_TEST_EXECUTABLE, FINISHED]);

    assert!(matches!(
        reported_executable(&report, "xtask"),
        Err(TestExecutableRefusal::Ambiguous { target }) if target == "xtask"
    ));
}

#[test]
fn a_test_executable_of_another_target_is_not_selected() {
    let report = report(&[TEST_EXECUTABLE, FINISHED]);

    assert!(matches!(
        reported_executable(&report, "cli_contract"),
        Err(TestExecutableRefusal::Missing { target }) if target == "cli_contract"
    ));
}

#[test]
fn a_report_line_with_a_duplicate_member_is_refused() {
    let duplicated = r#"{"reason":"build-finished","reason":"compiler-artifact"}"#;
    let report = report(&[TEST_EXECUTABLE, duplicated]);

    assert!(matches!(
        reported_executable(&report, "xtask"),
        Err(TestExecutableRefusal::MalformedReport { .. })
    ));
}

#[test]
fn a_truncated_report_line_is_refused() {
    let report = report(&[r#"{"reason":"compiler-artifact","executable":"/target/de"#]);

    assert!(matches!(
        reported_executable(&report, "xtask"),
        Err(TestExecutableRefusal::MalformedReport { .. })
    ));
}

#[test]
fn a_report_that_is_not_unicode_is_refused() {
    assert!(matches!(
        reported_executable(&[0xff, b'\n'], "xtask"),
        Err(TestExecutableRefusal::NotUnicode {
            stream: "cargo's artifact report"
        })
    ));
}
