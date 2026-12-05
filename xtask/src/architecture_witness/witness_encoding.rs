//! This module owns the witness's translation into canonical JSON.

use super::canonical_json::JsonValue;
use super::exception_entry::ExceptionEntry;
use super::known_limitation::KnownLimitation;
use super::violation::Violation;
use super::witness::ArchitectureWitness;
use super::{WITNESS_FORMAT, WITNESS_FORMAT_VERSION};

/// The members of the witness object.
pub(super) const WITNESS_MEMBERS: [&str; 11] = [
    "checked_commit",
    "checker_version",
    "exceptions_used",
    "format",
    "format_version",
    "governed_modules",
    "known_limitations",
    "mechanism",
    "policy_digest",
    "rule_version",
    "violations",
];
/// The members of the `checked_commit` object.
pub(super) const COMMIT_MEMBERS: [&str; 2] = ["commit", "tree"];
/// The members of one `exceptions_used` item.
pub(super) const EXCEPTION_MEMBERS: [&str; 5] =
    ["approving_adr", "file", "name", "owner", "retirement_issue"];
/// The members of one `known_limitations` item.
pub(super) const LIMITATION_MEMBERS: [&str; 3] = ["corpus", "fixture", "kind"];
/// The members of one `violations` item.
pub(super) const VIOLATION_MEMBERS: [&str; 2] = ["file", "name"];

/// Writes the one canonical encoding of an admitted witness.
pub(super) fn encode(witness: &ArchitectureWitness) -> Vec<u8> {
    let policy = witness.policy();
    let findings = witness.findings();
    let commit = witness.checked_commit();
    JsonValue::object([
        (
            "checked_commit",
            JsonValue::object([
                ("commit", JsonValue::string(commit.commit())),
                ("tree", JsonValue::string(commit.tree().word())),
            ]),
        ),
        (
            "checker_version",
            JsonValue::string(witness.checker_version()),
        ),
        (
            "exceptions_used",
            array(&findings.exceptions_used, exception),
        ),
        ("format", JsonValue::string(WITNESS_FORMAT)),
        ("format_version", JsonValue::string(WITNESS_FORMAT_VERSION)),
        (
            "governed_modules",
            array(policy.governed_modules(), |module| {
                JsonValue::string(module)
            }),
        ),
        (
            "known_limitations",
            array(&findings.known_limitations, limitation),
        ),
        ("mechanism", JsonValue::string(policy.mechanism())),
        ("policy_digest", JsonValue::string(policy.digest().as_hex())),
        (
            "rule_version",
            JsonValue::Unsigned(u64::from(policy.rule_version())),
        ),
        ("violations", array(&findings.violations, violation)),
    ])
    .to_canonical_bytes()
}

fn array<'items, Item: 'items>(
    items: impl IntoIterator<Item = &'items Item>,
    encode_item: impl Fn(&Item) -> JsonValue,
) -> JsonValue {
    JsonValue::Array(items.into_iter().map(encode_item).collect())
}

fn exception(entry: &ExceptionEntry) -> JsonValue {
    JsonValue::object([
        ("approving_adr", JsonValue::string(entry.approving_adr())),
        ("file", JsonValue::string(entry.file())),
        ("name", JsonValue::string(entry.name())),
        ("owner", JsonValue::string(entry.owner())),
        (
            "retirement_issue",
            JsonValue::string(entry.retirement_issue()),
        ),
    ])
}

fn limitation(entry: &KnownLimitation) -> JsonValue {
    JsonValue::object([
        ("corpus", JsonValue::string(entry.corpus())),
        ("fixture", JsonValue::string(entry.fixture())),
        ("kind", JsonValue::string(entry.kind().word())),
    ])
}

fn violation(entry: &Violation) -> JsonValue {
    JsonValue::object([
        ("file", JsonValue::string(entry.file())),
        ("name", JsonValue::string(entry.name())),
    ])
}
