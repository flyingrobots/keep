//! Repository dependency-policy configuration regression evidence.

const CI_WORKFLOW: &str = include_str!("../../.github/workflows/ci.yml");
const POLICY: &str = include_str!("../../deny.toml");

#[test]
fn fuzz_dependency_gate_uses_the_reviewed_repository_policy() {
    assert!(
        CI_WORKFLOW
            .contains("cargo deny --manifest-path fuzz/Cargo.toml check --config ../deny.toml")
    );
}

#[test]
fn fuzz_only_license_exceptions_are_package_and_version_scoped() {
    for exception in [
        r#"crate = "libfuzzer-sys@0.4.13""#,
        r#"crate = "memchr@2.8.3""#,
        r#"crate = "winx@0.36.5""#,
        r#"crate = "zmij@1.0.23""#,
    ] {
        assert!(POLICY.contains(exception), "missing {exception}");
    }
}

#[test]
fn root_dependency_gate_checks_every_workspace_member() {
    let steps: Vec<&str> = CI_WORKFLOW
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("run: cargo deny") && !line.contains("--manifest-path"))
        .collect();

    assert_eq!(steps, ["run: cargo deny --workspace check"]);
}

#[test]
fn xtask_only_license_exception_is_package_and_version_scoped() {
    assert!(POLICY.contains(r#"{ allow = ["Zlib"], crate = "foldhash@0.2.0" },"#));
}

#[test]
fn duplicate_versions_are_admitted_one_package_version_at_a_time() {
    assert!(POLICY.contains(r#"multiple-versions = "warn""#));
    assert!(POLICY.contains(r#"crate = "io-lifetimes@2.0.4""#));
}

#[test]
fn exceptions_matched_by_only_one_workspace_do_not_warn_in_the_other() {
    assert!(POLICY.contains(r#"unused-license-exception = "allow""#));
}
