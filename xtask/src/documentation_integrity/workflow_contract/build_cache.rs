//! This module owns the reviewed Rust build-cache step of the CI workflow.
//!
//! The cache restores the Cargo registry and compiled dependencies so a job
//! does not rebuild them from source. It never supplies a verdict: Cargo
//! still fingerprints every input and rebuilds what changed. The admission
//! record is `docs/dependencies/actions-cache-6.1.0.md`.

use yaml_rust2::Yaml;

use super::mapping_has_exact_fields;

/// The reviewed `actions/cache` commit (v6.1.0).
pub(super) const CACHE_ACTION: &str = "actions/cache@55cc8345863c7cc4c66a329aec7e433d2d1c52a9";
/// Any reference to `actions/cache`, pinned or not.
pub(super) const CACHE_ACTION_PREFIX: &str = "actions/cache@";
/// The reviewed cached paths: the Cargo registry and the target directory
/// without incremental state, which is large and which CI never reuses.
const CACHE_PATHS: &str = concat!(
    "~/.cargo/registry/index/\n",
    "~/.cargo/registry/cache/\n",
    "~/.cargo/git/db/\n",
    "target/\n",
    "!target/*/incremental/",
);
/// Every key ends with the runner and the hash of the lockfile and the
/// toolchain file, so a changed dependency graph or toolchain never restores
/// another graph's artifacts.
const CACHE_KEY_SUFFIX: &str =
    "-${{ runner.os }}-${{ runner.arch }}-${{ hashFiles('Cargo.lock', 'rust-toolchain.toml') }}";

/// Whether a step references the cache action at any revision.
pub(super) fn is_cache_step(step: &Yaml) -> bool {
    step["uses"]
        .as_str()
        .is_some_and(|action| action.starts_with(CACHE_ACTION_PREFIX))
}

/// Admits one cache step, or returns the requirement it violates.
///
/// The step must use the pinned commit, carry only `name`, `uses` and `with`,
/// and take exactly the reviewed `path` and a `key` made of a job label and
/// [`CACHE_KEY_SUFFIX`]. No `restore-keys` input is admitted: a fallback key
/// would restore a cache built from another lockfile.
pub(super) fn admit(step: &Yaml) -> Result<(), &'static str> {
    if step["uses"].as_str() != Some(CACHE_ACTION) {
        return Err("build cache action is pinned");
    }
    if !mapping_has_exact_fields(step, &["name", "uses", "with"]) {
        return Err("build cache step fields are exactly name, uses and with");
    }
    let inputs = &step["with"];
    if !mapping_has_exact_fields(inputs, &["path", "key"]) {
        return Err("build cache inputs are exactly path and key");
    }
    if inputs["path"]
        .as_str()
        .map(|paths| paths.trim_end_matches('\n'))
        != Some(CACHE_PATHS)
    {
        return Err("build cache paths are the reviewed registry and target paths");
    }
    let labelled = inputs["key"]
        .as_str()
        .and_then(|key| key.strip_suffix(CACHE_KEY_SUFFIX))
        .is_some_and(is_job_label);
    if labelled {
        Ok(())
    } else {
        Err("build cache key is a job label, the runner and the lockfile and toolchain hash")
    }
}

/// A job label is non-empty lowercase ASCII letters, digits and hyphens.
fn is_job_label(label: &str) -> bool {
    !label.is_empty()
        && label
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}
