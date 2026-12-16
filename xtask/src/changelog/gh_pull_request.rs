//! This module owns admitting GitHub's answer to
//! `gh pr view N --json body,mergeCommit,mergedAt,number` as one merged
//! change. The answer is untrusted text: it is parsed by the repository's
//! duplicate-refusing JSON parser, held to exactly the requested members, and
//! cross-checked against the first-parent commit that merged it.

#[expect(
    clippy::duplicate_mod,
    reason = "GitHub's answer is admitted by the repository's one duplicate-refusing JSON parser"
)]
#[path = "../documentation_integrity/node_toolchain/unique_json.rs"]
mod unique_json;

use serde_json::{Map, Value};

use super::changelog_error::ChangelogError;
use super::first_parent::FirstParentMerge;
use super::release_identity::PullRequestNumber;
use super::release_inputs::ReleaseChange;
use super::section::{SectionText, extract};
use super::utc_instant::UtcInstant;

/// The `--json` fields the release requests, in `gh`'s order.
pub(super) const GH_FIELDS: &str = "body,mergeCommit,mergedAt,number";
const MEMBERS: [&str; 4] = ["body", "mergeCommit", "mergedAt", "number"];

/// Admits the answer for the pull request `merge` names.
///
/// # Errors
///
/// Refuses an answer that is not exactly the requested object, names another
/// pull request, is not merged, or names another merge commit.
pub(super) fn admit(
    merge: &FirstParentMerge,
    answer: &str,
) -> Result<ReleaseChange, ChangelogError> {
    let number = merge.number;
    let problem = |problem| ChangelogError::PullRequestResponse { number, problem };
    let value = unique_json::parse(answer).map_err(|_| problem("not duplicate-free JSON"))?;
    let object = value
        .as_object()
        .ok_or_else(|| problem("not a JSON object"))?;
    let exact =
        object.len() == MEMBERS.len() && MEMBERS.iter().all(|key| object.contains_key(*key));
    if !exact {
        return Err(problem(
            "members are not exactly body, mergeCommit, mergedAt and number",
        ));
    }
    let answered = object
        .get("number")
        .and_then(Value::as_u64)
        .and_then(PullRequestNumber::from_u64);
    if answered != Some(number) {
        return Err(problem("number is not the requested pull request"));
    }
    let merged_at = merged_at(object).ok_or_else(|| problem("mergedAt is not a merge time"))?;
    check_merge_commit(merge, object)?;
    let body = match object.get("body") {
        Some(Value::String(body)) => body.as_str(),
        Some(Value::Null) => "",
        _ => return Err(problem("body is not a string")),
    };
    Ok(ReleaseChange {
        number,
        merge_commit: merge.commit.clone(),
        merged_at,
        section: extract(body).unwrap_or_else(|| SectionText::recorded(String::new())),
    })
}

fn merged_at(object: &Map<String, Value>) -> Option<UtcInstant> {
    object
        .get("mergedAt")
        .and_then(Value::as_str)
        .and_then(UtcInstant::parse)
}

fn check_merge_commit(
    merge: &FirstParentMerge,
    object: &Map<String, Value>,
) -> Result<(), ChangelogError> {
    let commit = object.get("mergeCommit").and_then(Value::as_object);
    let oid = commit
        .filter(|commit| commit.len() == 1)
        .and_then(|commit| commit.get("oid"))
        .and_then(Value::as_str)
        .ok_or(ChangelogError::PullRequestResponse {
            number: merge.number,
            problem: "mergeCommit is not exactly one oid",
        })?;
    if oid == merge.commit.as_str() {
        return Ok(());
    }
    Err(ChangelogError::MergeCommitMismatch {
        number: merge.number,
        expected: merge.commit.clone(),
        observed: oid.to_owned(),
    })
}
