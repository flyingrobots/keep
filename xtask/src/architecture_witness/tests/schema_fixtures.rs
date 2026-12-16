//! Laws over the schema-validation fixtures in
//! `conformance/architecture-witness/v1/schema/`: what each one holds, and
//! what the canonical decoder does with its `value`.
//!
//! The JSON Schema half of each fixture's outcome is shown by the pinned
//! Draft 2020-12 validator that `cargo xtask documentation-integrity-check`
//! runs: every fixture under `accepted/` and `differences/` must validate,
//! and every fixture under `rejected/` and every bare golden witness must
//! not. These laws show the decoder half. A fixture under `differences/` is
//! an intentional difference: the schema accepts it and the decoder refuses
//! it, with the exact refusal stated here.
//!
//! Every fixture is one Parley-vous result line: [`LINE_PREFIX`], a witness,
//! then `}`. The laws require that framing exactly, so the `value` they
//! decode is the `value` the validator saw.

use crate::protocol_admission::RelativePathError;

use super::super::{
    ArchitectureWitness, CanonicalJsonError as Json, TextRefusal, WitnessDecodeError as Refusal,
    WitnessError, WitnessField, WitnessObject,
};
use super::mutation::{only_offset, path, text, unknown};
use super::{CLEAN, ESCAPED, EXCEPTION, Law, VIOLATION};

/// Everything before the witness in each fixture.
const LINE_PREFIX: &[u8] = b"{\"_schema\":{\"id\":\"keep.architecture.witness\",\"version\":\"1.0.0\"},\"event\":\"result\",\"run\":\"keep-architecture-witness-fixture\",\"seq\":1,\"t\":\"2026-12-05T00:00:00Z\",\"value\":";

macro_rules! fixture {
    ($path:literal) => {
        include_bytes!(concat!(
            "../../../../conformance/architecture-witness/v1/schema/",
            $path,
            ".result.json"
        ))
    };
}

/// The witness a fixture carries, after its exact framing is checked.
fn value_of(line: &[u8]) -> Result<&[u8], String> {
    line.strip_prefix(LINE_PREFIX)
        .and_then(|rest| rest.strip_suffix(b"}"))
        .ok_or_else(|| "the fixture is not framed as a result line".to_owned())
}

fn decoded(line: &[u8]) -> Result<Result<ArchitectureWitness, Refusal>, String> {
    Ok(ArchitectureWitness::decode(value_of(line)?))
}

#[test]
fn each_accepted_fixture_carries_its_golden_witness_unchanged() -> Law {
    for (line, golden) in [
        (&fixture!("accepted/clean")[..], CLEAN),
        (fixture!("accepted/violation"), VIOLATION),
        (fixture!("accepted/exception"), EXCEPTION),
        (fixture!("accepted/escaped"), ESCAPED),
    ] {
        assert_eq!(value_of(line)?, golden);
    }
    Ok(())
}

/// The schema refuses these, and so does the decoder.
#[test]
fn each_rejected_fixture_is_refused_by_the_decoder_too() -> Law {
    let cases: [(&[u8], Refusal); 4] = [
        (
            fixture!("rejected/uppercase-policy-digest"),
            text(WitnessField::PolicyDigest, TextRefusal::NotLowerHex),
        ),
        (
            fixture!("rejected/empty-governed-modules"),
            Refusal::Invalid(WitnessError::GovernedModulesEmpty),
        ),
        (
            fixture!("rejected/rule-version-over-u32"),
            Refusal::RuleVersionExceedsMaximum {
                maximum: u32::MAX,
                observed: 4_294_967_296,
            },
        ),
        (
            fixture!("rejected/unknown-tree-state"),
            Refusal::UnknownWord {
                object: WitnessObject::CheckedCommit,
                member: "tree",
                observed: "dirty".to_owned(),
            },
        ),
    ];
    for (line, refusal) in cases {
        assert_eq!(decoded(line)?, Err(refusal));
    }
    Ok(())
}

/// `maxLength` counts characters and the decoder counts bytes: 128 `é` are
/// 128 characters, within the schema's 255, and 256 bytes, over the
/// decoder's 255.
#[test]
fn a_name_within_the_schema_character_bound_and_over_the_byte_bound_is_refused() -> Law {
    let line = fixture!("differences/multibyte-over-byte-bound");
    let version = "\u{e9}".repeat(128);
    assert_eq!((version.chars().count(), version.len()), (128, 256));
    only_offset(value_of(line)?, version.as_bytes())?;
    assert_eq!(
        decoded(line)?,
        Err(text(
            WitnessField::CheckerVersion,
            TextRefusal::TooLong {
                maximum: 255,
                observed: 256
            }
        ))
    );
    Ok(())
}

/// The schema states array order only in prose.
#[test]
fn violations_out_of_order_are_refused_though_the_schema_admits_them() -> Law {
    assert_eq!(
        decoded(fixture!("differences/unsorted-violations"))?,
        Err(Refusal::NotAscending {
            field: WitnessField::Violations,
            index: 1
        })
    );
    Ok(())
}

/// The schema is open, as Parley-vous schemas are; the decoder is closed.
#[test]
fn an_unknown_member_is_refused_though_the_open_schema_admits_it() -> Law {
    assert_eq!(
        decoded(fixture!("differences/unknown-member"))?,
        Err(unknown(WitnessObject::Witness, "zone"))
    );
    Ok(())
}

/// The schema states no control-character rule; U+0085 is written raw.
#[test]
fn a_c1_control_character_is_refused_though_the_schema_admits_it() -> Law {
    assert_eq!(
        decoded(fixture!("differences/c1-control-character"))?,
        Err(text(
            WitnessField::ViolationName,
            TextRefusal::ControlCharacter
        ))
    );
    Ok(())
}

/// The schema states no path profile.
#[test]
fn a_path_with_a_parent_segment_is_refused_though_the_schema_admits_it() -> Law {
    assert_eq!(
        decoded(fixture!("differences/parent-segment-path"))?,
        Err(path(
            WitnessField::ViolationFile,
            RelativePathError::ParentSegment
        ))
    );
    Ok(())
}

/// The checker version member as the clean golden witness writes it.
const CHECKER_VERSION_MEMBER: &[u8] = b"\"checker_version\":\"0.0.0\",";

/// A validator sees parsed values, so it cannot see a repeated member. The
/// offset comes from the golden fixture.
#[test]
fn a_repeated_member_is_refused_though_the_schema_admits_it() -> Law {
    let repeated =
        only_offset(CLEAN, CHECKER_VERSION_MEMBER)?.saturating_add(CHECKER_VERSION_MEMBER.len());
    assert_eq!(
        decoded(fixture!("differences/duplicate-member"))?,
        Err(Refusal::Json(Json::MemberDuplicated {
            offset: repeated,
            name: "checker_version".to_owned()
        }))
    );
    Ok(())
}

/// A validator sees parsed values, so it cannot see a noncanonical spelling.
/// The offset comes from the golden fixture.
#[test]
fn whitespace_outside_the_profile_is_refused_though_the_schema_admits_it() -> Law {
    let colon =
        only_offset(CLEAN, CHECKER_VERSION_MEMBER)?.saturating_add(b"\"checker_version\":".len());
    assert_eq!(
        decoded(fixture!("differences/noncanonical-whitespace"))?,
        Err(Refusal::Json(Json::Whitespace { offset: colon }))
    );
    Ok(())
}
