//! Corruption laws for the record: each single-field mutation of a golden
//! fixture is refused with the refusal that names it.

use crate::protocol_admission::RelativePathError;

use super::super::{
    JsonKind, TextRefusal, WitnessDecodeError as Refusal, WitnessError, WitnessField, WitnessObject,
};
use super::mutation::{assert_each_is_refused, swap};
use super::{CLEAN, EXCEPTION, Law, VIOLATION};

const fn text(field: WitnessField, refusal: TextRefusal) -> Refusal {
    Refusal::Invalid(WitnessError::Text { field, refusal })
}

const fn path(field: WitnessField, refusal: RelativePathError) -> Refusal {
    Refusal::Invalid(WitnessError::Path { field, refusal })
}

const fn wrong_kind(object: WitnessObject, member: &'static str, expected: JsonKind) -> Refusal {
    Refusal::WrongKind {
        object,
        member: Some(member),
        expected,
    }
}

const fn missing(object: WitnessObject, name: &'static str) -> Refusal {
    Refusal::MissingMember { object, name }
}

fn unknown(object: WitnessObject, name: &str) -> Refusal {
    Refusal::UnknownMember {
        object,
        name: name.to_owned(),
    }
}

#[test]
fn each_mutation_of_the_witness_members_is_refused() -> Law {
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
        swap(CLEAN, b"\"policy_digest\":\"e", b"\"policy_digest\":\"").breaks(
            "a 64-digit policy digest",
            0,
            |_| {
                text(
                    WitnessField::PolicyDigest,
                    TextRefusal::HexLength { observed: 63 },
                )
            },
        ),
        swap(CLEAN, b"\"policy_digest\":\"e", b"\"policy_digest\":\"E").breaks(
            "a lowercase policy digest",
            0,
            |_| text(WitnessField::PolicyDigest, TextRefusal::NotLowerHex),
        ),
        swap(CLEAN, b"\"violations\":[]", b"\"violations\":{}").breaks(
            "an array of violations",
            0,
            |_| wrong_kind(WitnessObject::Witness, "violations", JsonKind::Array),
        ),
    ];
    Ok(assert_each_is_refused(&mutations, 11)?)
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
fn each_mutation_of_the_violations_is_refused() -> Law {
    let file = b"\"file\":\"src/pipeline/sink.rs\"";
    let mutations = [
        swap(VIOLATION, file, b"\"file\":\"src/store/sink.rs\"").breaks(
            "sorted violations",
            0,
            |_| Refusal::NotAscending {
                field: WitnessField::Violations,
                index: 1,
            },
        ),
        swap(VIOLATION, file, b"\"file\":\"/src/pipeline/sink.rs\"").breaks(
            "a relative violation path",
            0,
            |_| path(WitnessField::ViolationFile, RelativePathError::Absolute),
        ),
        swap(VIOLATION, file, b"\"file\":\"src/../sink.rs\"").breaks(
            "a violation path with no parent segment",
            0,
            |_| {
                path(
                    WitnessField::ViolationFile,
                    RelativePathError::ParentSegment,
                )
            },
        ),
        swap(VIOLATION, b"\"name\":\"*\"", b"\"name\":\"\\n\"").breaks(
            "a violation name with no control character",
            0,
            |_| text(WitnessField::ViolationName, TextRefusal::ControlCharacter),
        ),
        swap(VIOLATION, b"\"name\":\"*\"}", b"\"line\":7,\"name\":\"*\"}").breaks(
            "the closed violation member set",
            0,
            |_| unknown(WitnessObject::Violation, "line"),
        ),
        swap(VIOLATION, b",\"name\":\"*\"", b"").breaks("the required violation name", 0, |_| {
            missing(WitnessObject::Violation, "name")
        }),
        swap(
            VIOLATION,
            b"{\"file\":\"src/pipeline/sink.rs\",\"name\":\"*\"}",
            b"\"src/pipeline/sink.rs\"",
        )
        .breaks("object violations", 0, |_| Refusal::WrongKind {
            object: WitnessObject::Violation,
            member: None,
            expected: JsonKind::Object,
        }),
    ];
    Ok(assert_each_is_refused(&mutations, 7)?)
}

#[test]
fn each_mutation_of_the_exceptions_used_is_refused() -> Law {
    let entry = b"{\"file\":\"src/store/reference_port_tests.rs\",\"name\":\"ReferenceStore\",\"owner\":\"#255\"}";
    let twice = b"{\"file\":\"src/store/reference_port_tests.rs\",\"name\":\"ReferenceStore\",\"owner\":\"#255\"},{\"file\":\"src/store/reference_port_tests.rs\",\"name\":\"ReferenceStore\",\"owner\":\"#255\"}";
    let mutations = [
        swap(EXCEPTION, b",\"owner\":\"#255\"", b"").breaks(
            "the required exception owner",
            0,
            |_| missing(WitnessObject::Exception, "owner"),
        ),
        swap(EXCEPTION, b"\"owner\":\"#255\"", b"\"owner\":\"\"").breaks(
            "a non-empty exception owner",
            0,
            |_| text(WitnessField::ExceptionOwner, TextRefusal::Empty),
        ),
        swap(
            EXCEPTION,
            b"\"file\":\"src/store/reference_port_tests.rs\"",
            b"\"file\":\"src\\\\store\"",
        )
        .breaks("an exception path with no backslash", 0, |_| {
            path(WitnessField::ExceptionFile, RelativePathError::Backslash)
        }),
        swap(EXCEPTION, entry, twice).breaks("distinct exceptions", 0, |_| Refusal::NotAscending {
            field: WitnessField::ExceptionsUsed,
            index: 1,
        }),
    ];
    Ok(assert_each_is_refused(&mutations, 4)?)
}

#[test]
fn each_mutation_of_the_known_limitations_is_refused() -> Law {
    let first = b"{\"corpus\":\"keep.architecture-zoo/v1\",\"fixture\":\"alias-block-local-returned\",\"kind\":\"cannot-enforce\"}";
    let mutations = [
        swap(CLEAN, b"\"fixture\":\"alias-generic\",\"kind\":\"cannot-enforce\"", b"\"fixture\":\"alias-generic\",\"kind\":\"detects\"")
            .breaks("the limitation vocabulary", 0, |_| Refusal::UnknownWord { object: WitnessObject::Limitation, member: "kind", observed: "detects".to_owned() }),
        swap(CLEAN, b"\"fixture\":\"alias-block-local-returned\"", b"\"fixture\":\"alias-zebra\"")
            .breaks("sorted limitations", 0, |_| Refusal::NotAscending { field: WitnessField::KnownLimitations, index: 1 }),
        swap(CLEAN, first, b"{\"corpus\":\"\",\"fixture\":\"alias-block-local-returned\",\"kind\":\"cannot-enforce\"}")
            .breaks("a non-empty limitation corpus", 0, |_| text(WitnessField::LimitationCorpus, TextRefusal::Empty)),
        swap(CLEAN, first, b"{\"corpus\":\"keep.architecture-zoo/v1\",\"kind\":\"cannot-enforce\"}")
            .breaks("the required limitation fixture", 0, |_| missing(WitnessObject::Limitation, "fixture")),
    ];
    Ok(assert_each_is_refused(&mutations, 4)?)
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
