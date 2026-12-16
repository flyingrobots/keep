//! Repository dependency-policy configuration regression evidence.
//!
//! Policy laws read `deny.toml` and the lockfiles as parsed TOML values, so a
//! comment, a quoting style or a line layout can neither satisfy nor evade them.

use std::error::Error;

use toml::{Table, Value};

type LawResult = Result<(), Box<dyn Error>>;

const CI_WORKFLOW: &str = include_str!("../../.github/workflows/ci.yml");
const POLICY: &str = include_str!("../../deny.toml");
const ROOT_LOCK: &str = include_str!("../../Cargo.lock");
const FUZZ_LOCK: &str = include_str!("../../fuzz/Cargo.lock");
const MEMCHR_LOCK: &str = "[[package]]\nname = \"memchr\"\nversion = \"2.8.3\"\n";

#[test]
fn fuzz_dependency_gate_uses_the_reviewed_repository_policy() {
    assert!(
        CI_WORKFLOW
            .contains("cargo deny --manifest-path fuzz/Cargo.toml check --config ../deny.toml")
    );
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
fn fuzz_only_license_exceptions_are_package_and_version_scoped() -> LawResult {
    let policy = parse(POLICY)?;
    for exception in [
        "libfuzzer-sys@0.4.13",
        "memchr@2.8.3",
        "winx@0.36.5",
        "zmij@1.0.23",
    ] {
        assert!(
            exception_allows(&policy, exception).is_some(),
            "missing {exception}"
        );
    }
    Ok(())
}

#[test]
fn xtask_only_license_exception_is_package_and_version_scoped() -> LawResult {
    let policy = parse(POLICY)?;
    assert_eq!(
        exception_allows(&policy, "foldhash@0.2.0"),
        Some(vec!["Zlib"])
    );
    Ok(())
}

#[test]
fn duplicate_versions_are_admitted_one_package_version_at_a_time() -> LawResult {
    let policy = parse(POLICY)?;
    assert_eq!(setting(&policy, "bans", "multiple-versions"), Some("warn"));
    assert_eq!(skip_crates(&policy), ["io-lifetimes@2.0.4"]);
    Ok(())
}

#[test]
fn exceptions_matched_by_only_one_workspace_do_not_warn_in_the_other() -> LawResult {
    let policy = parse(POLICY)?;
    assert_eq!(
        setting(&policy, "licenses", "unused-license-exception"),
        Some("allow")
    );
    Ok(())
}

#[test]
fn every_license_exception_names_a_locked_package() -> LawResult {
    let policy = parse(POLICY)?;
    assert!(exception_crates(&policy).contains(&"winx@0.36.5"));
    let stale = stale_exceptions(&policy, &[parse(ROOT_LOCK)?, parse(FUZZ_LOCK)?]);
    assert!(
        stale.is_empty(),
        "license exceptions name no locked package: {stale:?}"
    );
    Ok(())
}

#[test]
fn an_exception_absent_from_every_lockfile_is_reported_by_name() -> LawResult {
    let policy = parse(
        "[licenses]\nexceptions = [\n  { allow = [\"MIT\"], crate = \"memchr@2.8.3\" },\n  { allow = [\"MIT\"], crate = \"left-pad@9.9.9\" },\n]\n",
    )?;
    assert_eq!(
        stale_exceptions(&policy, &[parse(MEMCHR_LOCK)?]),
        ["left-pad@9.9.9"]
    );
    Ok(())
}

#[test]
fn a_single_quoted_stale_exception_is_reported() -> LawResult {
    let policy =
        parse("[licenses]\nexceptions = [\n  { allow = ['MIT'], crate = 'left-pad@9.9.9' },\n]\n")?;
    assert_eq!(
        stale_exceptions(&policy, &[parse(MEMCHR_LOCK)?]),
        ["left-pad@9.9.9"]
    );
    Ok(())
}

#[test]
fn a_stale_exception_sharing_a_line_with_another_is_reported() -> LawResult {
    let policy = parse(
        "[licenses]\nexceptions = [\n  { allow = [\"MIT\"], crate = \"memchr@2.8.3\" }, { allow = [\"MIT\"], crate = \"left-pad@9.9.9\" },\n]\n",
    )?;
    assert_eq!(
        stale_exceptions(&policy, &[parse(MEMCHR_LOCK)?]),
        ["left-pad@9.9.9"]
    );
    Ok(())
}

#[test]
fn a_skip_named_only_in_a_trailing_comment_admits_nothing() -> LawResult {
    let policy = parse("[bans]\nskip = [] # crate = \"io-lifetimes@2.0.4\"\n")?;
    assert!(skip_crates(&policy).is_empty());
    Ok(())
}

#[test]
fn every_skip_and_exception_names_its_package_with_a_crate_key() -> LawResult {
    let unchecked = entries_without_crate(&parse(POLICY)?);
    assert!(
        unchecked.is_empty(),
        "entries the policy laws cannot check: {unchecked:?}"
    );
    Ok(())
}

#[test]
fn legacy_name_and_version_entries_are_reported() -> LawResult {
    let policy = parse(
        "[bans]\nskip = [{ name = \"windows-sys\" }]\n[licenses]\nexceptions = [{ allow = [\"MIT\"], name = \"left-pad\", version = \"9.9.9\" }]\n",
    )?;
    assert_eq!(
        entries_without_crate(&policy),
        [
            "bans.skip: windows-sys",
            "licenses.exceptions: left-pad@9.9.9",
        ]
    );
    Ok(())
}

#[test]
fn an_exception_matches_a_locked_version_with_build_metadata() -> LawResult {
    let policy =
        parse("[licenses]\nexceptions = [{ allow = [\"MIT\"], crate = \"toml@1.2.3\" }]\n")?;
    let lock = parse("[[package]]\nname = \"toml\"\nversion = \"1.2.3+spec-1.1.0\"\n")?;
    assert!(stale_exceptions(&policy, &[lock]).is_empty());
    Ok(())
}

#[test]
fn a_commented_out_setting_does_not_count_as_policy() -> LawResult {
    let policy = parse("[licenses]\n# unused-license-exception = \"allow\"\n")?;
    assert_eq!(
        setting(&policy, "licenses", "unused-license-exception"),
        None
    );
    Ok(())
}

fn parse(text: &str) -> Result<Table, toml::de::Error> {
    text.parse::<Table>()
}

fn array<'a>(policy: &'a Table, section: &str, key: &str) -> &'a [Value] {
    policy
        .get(section)
        .and_then(|value| value.get(key))
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

fn setting<'a>(policy: &'a Table, section: &str, key: &str) -> Option<&'a str> {
    policy.get(section)?.get(key)?.as_str()
}

/// Every `[bans] skip` entry, written either as a bare spec or as a table.
fn skip_crates(policy: &Table) -> Vec<&str> {
    array(policy, "bans", "skip")
        .iter()
        .filter_map(|entry| entry.as_str().or_else(|| entry.get("crate")?.as_str()))
        .collect()
}

/// Skip and exception entries that name their package some other way, such as
/// cargo-deny's legacy `name`/`version` spelling. The laws cannot check them,
/// so they are refused rather than silently dropped.
fn entries_without_crate(policy: &Table) -> Vec<String> {
    let skips = array(policy, "bans", "skip")
        .iter()
        .filter(|entry| entry.as_str().is_none())
        .map(|entry| ("bans.skip", entry));
    let exceptions = array(policy, "licenses", "exceptions")
        .iter()
        .map(|entry| ("licenses.exceptions", entry));
    skips
        .chain(exceptions)
        .filter(|(_, entry)| entry.get("crate").and_then(Value::as_str).is_none())
        .map(|(section, entry)| format!("{section}: {}", legacy_name(entry)))
        .collect()
}

/// `name` or `name@version` from a legacy entry, so a refusal names it.
fn legacy_name(entry: &Value) -> String {
    let field = |key: &str| entry.get(key).and_then(Value::as_str);
    match (field("name"), field("version")) {
        (Some(name), Some(version)) => format!("{name}@{version}"),
        (Some(name), None) => name.to_owned(),
        (None, _) => format!("{entry:?}"),
    }
}

fn exception_crates(policy: &Table) -> Vec<&str> {
    array(policy, "licenses", "exceptions")
        .iter()
        .filter_map(|entry| entry.get("crate")?.as_str())
        .collect()
}

/// The licences one exact `crate@version` exception admits, if it exists.
fn exception_allows<'a>(policy: &'a Table, spec: &str) -> Option<Vec<&'a str>> {
    let entry = array(policy, "licenses", "exceptions")
        .iter()
        .find(|entry| entry.get("crate").and_then(Value::as_str) == Some(spec))?;
    entry
        .get("allow")?
        .as_array()?
        .iter()
        .map(Value::as_str)
        .collect()
}

/// `name@version` for every `[[package]]` entry of a `Cargo.lock`.
fn locked_packages(lock: &Table) -> Vec<String> {
    array_of(lock, "package")
        .iter()
        .filter_map(|package| {
            let name = package.get("name")?.as_str()?;
            let version = package.get("version")?.as_str()?;
            Some(format!("{name}@{version}"))
        })
        .collect()
}

fn array_of<'a>(table: &'a Table, key: &str) -> &'a [Value] {
    table
        .get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

/// The `crate@version` of every `[licenses] exceptions` entry that no lockfile
/// holds as a `[[package]]` name and version. Versions compare as semver does,
/// ignoring build metadata such as `+spec-1.1.0`.
fn stale_exceptions(policy: &Table, locks: &[Table]) -> Vec<String> {
    let locked: Vec<String> = locks.iter().flat_map(locked_packages).collect();
    exception_crates(policy)
        .into_iter()
        .filter(|exception| {
            !locked
                .iter()
                .any(|package| without_build_metadata(package) == without_build_metadata(exception))
        })
        .map(str::to_owned)
        .collect()
}

fn without_build_metadata(spec: &str) -> &str {
    spec.split_once('+').map_or(spec, |(release, _)| release)
}
