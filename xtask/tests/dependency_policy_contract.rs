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
    assert!(has_active_line(POLICY, r#"multiple-versions = "warn""#));
    assert!(has_active_fragment(
        POLICY,
        r#"crate = "io-lifetimes@2.0.4""#
    ));
}

#[test]
fn exceptions_matched_by_only_one_workspace_do_not_warn_in_the_other() {
    assert!(has_active_line(
        POLICY,
        r#"unused-license-exception = "allow""#
    ));
}

#[test]
fn every_license_exception_names_a_locked_package() {
    assert!(exception_crates(POLICY).contains(&"winx@0.36.5"));
    let stale = stale_exceptions(POLICY, &[ROOT_LOCK, FUZZ_LOCK]);
    assert!(
        stale.is_empty(),
        "license exceptions name no locked package: {stale:?}"
    );
}

#[test]
fn an_exception_absent_from_every_lockfile_is_reported_by_name() {
    let policy = "[licenses]\nexceptions = [\n  { allow = [\"MIT\"], crate = \"memchr@2.8.3\" },\n  { allow = [\"MIT\"], crate = \"left-pad@9.9.9\" },\n]\n";
    let lock = "[[package]]\nname = \"memchr\"\nversion = \"2.8.3\"\n";

    assert_eq!(stale_exceptions(policy, &[lock]), ["left-pad@9.9.9"]);
}

#[test]
fn a_single_quoted_stale_exception_is_reported() {
    let policy =
        "[licenses]\nexceptions = [\n  { allow = ['MIT'], crate = 'left-pad@9.9.9' },\n]\n";

    assert_eq!(stale_exceptions(policy, &[MEMCHR_LOCK]), ["left-pad@9.9.9"]);
}

#[test]
fn a_stale_exception_sharing_a_line_with_another_is_reported() {
    let policy = "[licenses]\nexceptions = [\n  { allow = [\"MIT\"], crate = \"memchr@2.8.3\" }, { allow = [\"MIT\"], crate = \"left-pad@9.9.9\" },\n]\n";

    assert_eq!(stale_exceptions(policy, &[MEMCHR_LOCK]), ["left-pad@9.9.9"]);
}

#[test]
fn a_skip_named_only_in_a_trailing_comment_admits_nothing() {
    let policy = "[bans]\nskip = [] # crate = \"io-lifetimes@2.0.4\"\n";

    assert!(!has_active_fragment(
        policy,
        r#"crate = "io-lifetimes@2.0.4""#
    ));
}

const MEMCHR_LOCK: &str = "[[package]]\nname = \"memchr\"\nversion = \"2.8.3\"\n";

#[test]
fn a_commented_out_setting_does_not_count_as_policy() {
    let policy = "[licenses]\n# unused-license-exception = \"allow\"\n";

    assert!(!has_active_line(
        policy,
        r#"unused-license-exception = "allow""#
    ));
}

const ROOT_LOCK: &str = include_str!("../../Cargo.lock");
const FUZZ_LOCK: &str = include_str!("../../fuzz/Cargo.lock");

/// Lines that TOML reads as content: a line whose first non-space character is
/// `#` is a comment and never counts as policy.
fn active_lines(text: &str) -> impl Iterator<Item = &str> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.starts_with('#'))
}

fn has_active_line(text: &str, expected: &str) -> bool {
    active_lines(text).any(|line| line == expected)
}

fn has_active_fragment(text: &str, expected: &str) -> bool {
    active_lines(text).any(|line| line.contains(expected))
}

/// The `crate@version` of every `[licenses] exceptions` entry that no lockfile
/// holds as a `[[package]]` name and version.
fn stale_exceptions(policy: &str, locks: &[&str]) -> Vec<String> {
    let locked: Vec<String> = locks
        .iter()
        .flat_map(|lock| locked_packages(lock))
        .collect();
    exception_crates(policy)
        .into_iter()
        .filter(|exception| !locked.iter().any(|package| package == exception))
        .map(str::to_owned)
        .collect()
}

/// The `crate = "..."` values inside the `exceptions = [ ... ]` array.
fn exception_crates(policy: &str) -> Vec<&str> {
    active_lines(policy)
        .skip_while(|line| *line != "exceptions = [")
        .skip(1)
        .take_while(|line| *line != "]")
        .filter_map(|line| quoted_after(line, "crate = \""))
        .collect()
}

/// `name@version` for every `[[package]]` entry of a `Cargo.lock`.
fn locked_packages(lock: &str) -> Vec<String> {
    let lines: Vec<&str> = lock.lines().collect();
    lines
        .windows(2)
        .filter_map(|pair| match pair {
            [name, version] => Some(format!(
                "{}@{}",
                quoted_after(name, "name = \"")?,
                quoted_after(version, "version = \"")?
            )),
            _ => None,
        })
        .collect()
}

fn quoted_after<'a>(line: &'a str, prefix: &str) -> Option<&'a str> {
    let (_, rest) = line.split_once(prefix)?;
    rest.split_once('"').map(|(value, _)| value)
}
