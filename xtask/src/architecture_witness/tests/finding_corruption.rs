//! Corruption laws for what a check found: each single-field mutation of a
//! violation, an exception used or a known limitation in a golden fixture
//! is refused with the refusal that names it.

use crate::protocol_admission::RelativePathError;

use super::super::{
    JsonKind, TextRefusal, WitnessDecodeError as Refusal, WitnessField, WitnessObject,
};
use super::mutation::{assert_each_is_refused, missing, path, swap, text, unknown};
use super::{CLEAN, EXCEPTION, Law, VIOLATION};

/// The exception fixture's one entry, and that entry written twice.
const ENTRY: &[u8] = b"{\"approving_adr\":\"docs/adr/0004-hexagonal-boundary-architecture.md\",\"file\":\"src/store/reference_port_tests.rs\",\"name\":\"ReferenceStore\",\"owner\":\"flyingrobots\",\"retirement_issue\":\"flyingrobots/keep#255\"}";
const TWICE: &[u8] = b"{\"approving_adr\":\"docs/adr/0004-hexagonal-boundary-architecture.md\",\"file\":\"src/store/reference_port_tests.rs\",\"name\":\"ReferenceStore\",\"owner\":\"flyingrobots\",\"retirement_issue\":\"flyingrobots/keep#255\"},{\"approving_adr\":\"docs/adr/0004-hexagonal-boundary-architecture.md\",\"file\":\"src/store/reference_port_tests.rs\",\"name\":\"ReferenceStore\",\"owner\":\"flyingrobots\",\"retirement_issue\":\"flyingrobots/keep#255\"}";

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
fn each_mutation_of_a_required_exception_field_is_refused() -> Law {
    let mutations = [
        swap(EXCEPTION, b",\"owner\":\"flyingrobots\"", b"").breaks(
            "the required exception owner",
            0,
            |_| missing(WitnessObject::Exception, "owner"),
        ),
        swap(EXCEPTION, b"\"owner\":\"flyingrobots\"", b"\"owner\":\"\"").breaks(
            "a non-empty exception owner",
            0,
            |_| text(WitnessField::ExceptionOwner, TextRefusal::Empty),
        ),
        swap(
            EXCEPTION,
            b",\"retirement_issue\":\"flyingrobots/keep#255\"",
            b"",
        )
        .breaks("the required retirement issue", 0, |_| {
            missing(WitnessObject::Exception, "retirement_issue")
        }),
        swap(
            EXCEPTION,
            b"\"retirement_issue\":\"flyingrobots/keep#255\"",
            b"\"retirement_issue\":\"\"",
        )
        .breaks("a non-empty retirement issue", 0, |_| {
            text(WitnessField::ExceptionRetirementIssue, TextRefusal::Empty)
        }),
    ];
    Ok(assert_each_is_refused(&mutations, 4)?)
}

#[test]
fn each_mutation_of_an_exception_path_member_set_or_order_is_refused() -> Law {
    let mutations = [
        swap(
            EXCEPTION,
            b"\"approving_adr\":\"docs/adr/0004-hexagonal-boundary-architecture.md\",",
            b"",
        )
        .breaks("the required decision record", 0, |_| {
            missing(WitnessObject::Exception, "approving_adr")
        }),
        swap(
            EXCEPTION,
            b"\"approving_adr\":\"docs/adr/",
            b"\"approving_adr\":\"/docs/adr/",
        )
        .breaks("a relative decision record path", 0, |_| {
            path(
                WitnessField::ExceptionApprovingAdr,
                RelativePathError::Absolute,
            )
        }),
        swap(
            EXCEPTION,
            b"\"name\":\"ReferenceStore\",\"owner\"",
            b"\"name\":\"ReferenceStore\",\"note\":\"x\",\"owner\"",
        )
        .breaks("the closed exception member set", 0, |_| {
            unknown(WitnessObject::Exception, "note")
        }),
        swap(
            EXCEPTION,
            b"\"file\":\"src/store/reference_port_tests.rs\"",
            b"\"file\":\"src\\\\store\"",
        )
        .breaks("an exception path with no backslash", 0, |_| {
            path(WitnessField::ExceptionFile, RelativePathError::Backslash)
        }),
        swap(EXCEPTION, ENTRY, TWICE).breaks("distinct exceptions", 0, |_| Refusal::NotAscending {
            field: WitnessField::ExceptionsUsed,
            index: 1,
        }),
    ];
    Ok(assert_each_is_refused(&mutations, 5)?)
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
