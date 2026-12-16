//! Corruption laws for the record's own members, its checked commit and its
//! governed modules: each single-field mutation of a golden fixture is
//! refused with the refusal that names it.

use super::super::{
    JsonKind, TextRefusal, WitnessDecodeError as Refusal, WitnessError, WitnessField, WitnessObject,
};
use super::mutation::{assert_each_is_refused, missing, swap, text, unknown, wrong_kind};
use super::{CLEAN, Law};

#[test]
fn each_mutation_of_the_record_identity_members_is_refused() -> Law {
    let mutations = [
        swap(
            CLEAN,
            b"\"violations\":[]}",
            b"\"violations\":[],\"zone\":1}",
        )
        .breaks("the closed member set", 0, |_| {
            unknown(WitnessObject::Witness, "zone")
        }),
        swap(CLEAN, b"\"checker_version\":\"0.0.0\",", b"").breaks(
            "the required checker version",
            0,
            |_| missing(WitnessObject::Witness, "checker_version"),
        ),
        swap(
            CLEAN,
            b"\"format\":\"keep.architecture.witness\"",
            b"\"format\":\"keep.architecture.report\"",
        )
        .breaks("the record name", 0, |_| Refusal::UnsupportedFormat {
            observed: "keep.architecture.report".to_owned(),
        }),
        swap(
            CLEAN,
            b"\"format_version\":\"1.0.0\"",
            b"\"format_version\":\"1.1.0\"",
        )
        .breaks("the record version", 0, |_| Refusal::UnsupportedVersion {
            observed: "1.1.0".to_owned(),
        }),
        swap(
            CLEAN,
            b"\"checker_version\":\"0.0.0\"",
            b"\"checker_version\":\"\"",
        )
        .breaks("a non-empty checker version", 0, |_| {
            text(WitnessField::CheckerVersion, TextRefusal::Empty)
        }),
        swap(
            CLEAN,
            b"\"mechanism\":\"keep.import-direction.resolver\"",
            b"\"mechanism\":7",
        )
        .breaks("a string mechanism", 0, |_| {
            wrong_kind(WitnessObject::Witness, "mechanism", JsonKind::String)
        }),
    ];
    Ok(assert_each_is_refused(&mutations, 6)?)
}

#[test]
fn each_mutation_of_the_policy_and_findings_members_is_refused() -> Law {
    let mutations = [
        swap(CLEAN, b"\"rule_version\":1,", b"\"rule_version\":\"1\",").breaks(
            "an integer rule version",
            0,
            |_| wrong_kind(WitnessObject::Witness, "rule_version", JsonKind::Unsigned),
        ),
        swap(
            CLEAN,
            b"\"rule_version\":1,",
            b"\"rule_version\":4294967296,",
        )
        .breaks("the rule version maximum", 0, |_| {
            Refusal::RuleVersionExceedsMaximum {
                maximum: u32::MAX,
                observed: 4_294_967_296,
            }
        }),
        swap(CLEAN, b"\"policy_digest\":\"9", b"\"policy_digest\":\"").breaks(
            "a 64-digit policy digest",
            0,
            |_| {
                text(
                    WitnessField::PolicyDigest,
                    TextRefusal::HexLength { observed: 63 },
                )
            },
        ),
        swap(
            CLEAN,
            b"\"policy_digest\":\"95b",
            b"\"policy_digest\":\"95B",
        )
        .breaks("a lowercase policy digest", 0, |_| {
            text(WitnessField::PolicyDigest, TextRefusal::NotLowerHex)
        }),
        swap(CLEAN, b"\"violations\":[]", b"\"violations\":{}").breaks(
            "an array of violations",
            0,
            |_| wrong_kind(WitnessObject::Witness, "violations", JsonKind::Array),
        ),
    ];
    Ok(assert_each_is_refused(&mutations, 5)?)
}

#[test]
fn each_mutation_of_the_checked_commit_is_refused() -> Law {
    let whole = b"\"checked_commit\":{\"commit\":\"99f8084eda4512cf0bcab6a95faffc339dd5cfe2\",\"tree\":\"clean\"}";
    let mutations = [
        swap(CLEAN, b"\"commit\":\"9", b"\"commit\":\"").breaks("a full commit name", 0, |_| {
            text(
                WitnessField::Commit,
                TextRefusal::HexLength { observed: 39 },
            )
        }),
        swap(CLEAN, b"\"commit\":\"99f8084ed", b"\"commit\":\"99F8084ed").breaks(
            "a lowercase commit name",
            0,
            |_| text(WitnessField::Commit, TextRefusal::NotLowerHex),
        ),
        swap(CLEAN, b"\"tree\":\"clean\"", b"\"tree\":\"dirty\"").breaks(
            "the tree vocabulary",
            0,
            |_| Refusal::UnknownWord {
                object: WitnessObject::CheckedCommit,
                member: "tree",
                observed: "dirty".to_owned(),
            },
        ),
        swap(CLEAN, b",\"tree\":\"clean\"", b"").breaks("the required tree state", 0, |_| {
            missing(WitnessObject::CheckedCommit, "tree")
        }),
        swap(
            CLEAN,
            b"\"tree\":\"clean\"}",
            b"\"tree\":\"clean\",\"tree_hash\":\"0\"}",
        )
        .breaks("the closed commit member set", 0, |_| {
            unknown(WitnessObject::CheckedCommit, "tree_hash")
        }),
        swap(
            CLEAN,
            whole,
            b"\"checked_commit\":\"99f8084eda4512cf0bcab6a95faffc339dd5cfe2\"",
        )
        .breaks("an object commit", 0, |_| {
            wrong_kind(
                WitnessObject::CheckedCommit,
                "checked_commit",
                JsonKind::Object,
            )
        }),
    ];
    Ok(assert_each_is_refused(&mutations, 6)?)
}

#[test]
fn each_mutation_of_the_governed_modules_is_refused() -> Law {
    let modules = b"[\"authenticated_read\",\"pipeline\",\"store\"]";
    let mutations = [
        swap(CLEAN, modules, b"[]").breaks("at least one governed module", 0, |_| {
            Refusal::Invalid(WitnessError::GovernedModulesEmpty)
        }),
        swap(
            CLEAN,
            modules,
            b"[\"authenticated_read\",\"store\",\"pipeline\"]",
        )
        .breaks("sorted governed modules", 0, |_| Refusal::NotAscending {
            field: WitnessField::GovernedModules,
            index: 2,
        }),
        swap(
            CLEAN,
            modules,
            b"[\"authenticated_read\",\"pipeline\",\"pipeline\"]",
        )
        .breaks("distinct governed modules", 0, |_| Refusal::NotAscending {
            field: WitnessField::GovernedModules,
            index: 2,
        }),
        swap(
            CLEAN,
            modules,
            b"[\"authenticated-read\",\"pipeline\",\"store\"]",
        )
        .breaks("identifier module names", 0, |_| {
            text(WitnessField::GovernedModules, TextRefusal::NotIdentifier)
        }),
        swap(CLEAN, modules, b"[1,\"pipeline\",\"store\"]").breaks(
            "string module names",
            0,
            |_| wrong_kind(WitnessObject::Witness, "governed_modules", JsonKind::String),
        ),
    ];
    Ok(assert_each_is_refused(&mutations, 5)?)
}

#[test]
fn a_record_that_is_not_an_object_is_refused() {
    assert_eq!(
        super::super::ArchitectureWitness::decode(b"[]"),
        Err(Refusal::WrongKind {
            object: WitnessObject::Witness,
            member: None,
            expected: JsonKind::Object
        })
    );
}
