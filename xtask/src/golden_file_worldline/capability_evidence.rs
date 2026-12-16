//! This module owns the binding between required capabilities and their laws.
//!
//! `capability-evidence.tsv` names, for a capability, each test law that
//! evidences it and the repository file that defines the law. The check is
//! text-level: it proves a `#[test]` function of that name is spelled in that
//! file and that the file is a module its test crate declares, so removing
//! the law or its `mod` line fails the check. It does not evaluate `cfg`,
//! compile the law, or prove the law asserts what its name says. Every
//! `required` capability must name at least one law.

use std::collections::BTreeSet;

use super::corpus_protocol::MAX_SOURCE_BYTES;
use super::{Corpus, GoldenError};

const EVIDENCE_COLUMNS: [&str; 3] = ["capability", "law_file", "law"];
const POSTURE_COLUMNS: [&str; 5] = [
    "capability",
    "posture",
    "first_milestone",
    "owning_issues",
    "claim",
];

/// Validates `capability-evidence.tsv` against `capabilities.tsv` and the tree.
///
/// The check performs bounded, blocking reads of both tables and of each named
/// law file (at most [`MAX_SOURCE_BYTES`] each) through no-follow opens, and
/// allocates bounded row and set state. It writes nothing.
///
/// # Errors
///
/// Returns [`GoldenError`] for corpus or repository I/O, or when a row names a
/// capability that is not `required`, a malformed or duplicate law coordinate,
/// or a law that the named file does not define.
pub(super) fn check(corpus: &Corpus, repository: &Corpus) -> Result<(), GoldenError> {
    let required = required_capabilities(corpus)?;
    let rows = corpus.rows(
        "capability-evidence.tsv",
        "# keep.golden-file-worldline.capability-evidence/v1",
        &EVIDENCE_COLUMNS,
    )?;
    let mut seen = BTreeSet::new();
    for row in rows {
        let capability = row.field("capability")?;
        let law_file = row.field("law_file")?;
        let law = row.field("law")?;
        if !seen.insert((capability.to_owned(), law_file.to_owned(), law.to_owned())) {
            return Err(GoldenError::violation(format!(
                "capability-evidence.tsv: duplicate row {capability} {law_file} {law}"
            )));
        }
        if !required.contains(capability) {
            return Err(GoldenError::violation(format!(
                "{capability}: evidence names a capability that is not required"
            )));
        }
        check_law(repository, capability, law_file, law)?;
    }
    let evidenced: BTreeSet<&str> = seen
        .iter()
        .map(|(capability, _, _)| capability.as_str())
        .collect();
    let unevidenced = required
        .iter()
        .find(|capability| !evidenced.contains(capability.as_str()));
    unevidenced.map_or(Ok(()), |capability| {
        Err(GoldenError::violation(format!(
            "{capability}: required capability has no evidence rows"
        )))
    })
}

fn required_capabilities(corpus: &Corpus) -> Result<BTreeSet<String>, GoldenError> {
    let rows = corpus.rows(
        "capabilities.tsv",
        "# keep.golden-file-worldline.capabilities/v1",
        &POSTURE_COLUMNS,
    )?;
    let mut required = BTreeSet::new();
    for row in rows {
        if row.field("posture")? == "required" {
            required.insert(row.field("capability")?.to_owned());
        }
    }
    Ok(required)
}

fn check_law(
    repository: &Corpus,
    capability: &str,
    law_file: &str,
    law: &str,
) -> Result<(), GoldenError> {
    let rust_under_tests = law_file.starts_with("tests/")
        && std::path::Path::new(law_file)
            .extension()
            .is_some_and(|extension| extension == "rs");
    if !rust_under_tests {
        return Err(GoldenError::violation(format!(
            "{capability}: law file {law_file} is not a Rust file under tests/"
        )));
    }
    if !is_snake_case_identifier(law) {
        return Err(GoldenError::violation(format!(
            "{capability}: law name {law:?} is not a snake_case identifier"
        )));
    }
    let bytes = repository
        .source_file(law_file)?
        .bounded_bytes(MAX_SOURCE_BYTES, law_file)?;
    let text = String::from_utf8(bytes).map_err(|source| GoldenError::Utf8 {
        path: law_file.into(),
        source,
    })?;
    if !defines_test(&text, law) {
        return Err(GoldenError::violation(format!(
            "{capability}: {law_file} defines no #[test] fn {law}"
        )));
    }
    check_registration(repository, capability, law_file, law)
}

fn check_registration(
    repository: &Corpus,
    capability: &str,
    law_file: &str,
    law: &str,
) -> Result<(), GoldenError> {
    let root = law_registration::crate_root(law_file).ok_or_else(|| {
        GoldenError::violation(format!(
            "{capability}: law file {law_file} has no test crate"
        ))
    })?;
    if law_registration::is_registered(repository, &root, law_file)? {
        return Ok(());
    }
    Err(GoldenError::violation(format!(
        "{capability}: {law_file} is not a module of test crate {root}, so {law} is never compiled"
    )))
}

/// True when a line `fn <law>(`, after indentation, follows a `#[test]` line
/// in code: not inside a comment or a string or character literal.
fn defines_test(text: &str, law: &str) -> bool {
    let signature = format!("fn {law}(");
    let code = code_view::code_view(text);
    let mut previous = "";
    for line in code.lines().map(str::trim) {
        if line.starts_with(&signature) && previous == "#[test]" {
            return true;
        }
        if !line.is_empty() {
            previous = line;
        }
    }
    false
}

fn is_snake_case_identifier(value: &str) -> bool {
    value
        .bytes()
        .next()
        .is_some_and(|byte| byte.is_ascii_lowercase() || byte == b'_')
        && value
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
}

#[path = "capability_evidence/code_view.rs"]
mod code_view;

#[path = "capability_evidence/law_registration.rs"]
mod law_registration;

#[cfg(test)]
#[path = "capability_evidence/tests.rs"]
mod tests;
