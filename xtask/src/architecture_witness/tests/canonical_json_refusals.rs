//! Corruption laws for the canonical JSON profile: every spelling the
//! profile does not write is refused by name.

use super::super::{
    ArchitectureWitness, CanonicalJsonError as Json, JSON_MAXIMUM_DEPTH, JSON_MAXIMUM_INTEGER,
    WITNESS_MAXIMUM_BYTES, WitnessDecodeError as Refusal,
};
use super::mutation::{Mutation, assert_each_is_refused, only_offset, replaced, swap};
use super::{CLEAN, Law, VIOLATION};

#[test]
fn bytes_after_the_record_are_refused() {
    let bytes = [CLEAN, b"\n"].concat();
    assert_eq!(
        ArchitectureWitness::decode(&bytes),
        Err(Refusal::Json(Json::TrailingBytes {
            offset: CLEAN.len()
        }))
    );
}

#[test]
fn whitespace_before_the_record_is_refused() {
    let bytes = [b" ", CLEAN].concat();
    assert_eq!(
        ArchitectureWitness::decode(&bytes),
        Err(Refusal::Json(Json::Whitespace { offset: 0 }))
    );
}

#[test]
fn a_record_cut_short_is_refused() -> Law {
    let (_, truncated) = CLEAN.split_last().ok_or("the fixture is empty")?;
    assert_eq!(
        ArchitectureWitness::decode(truncated),
        Err(Refusal::Json(Json::UnexpectedEnd))
    );
    Ok(())
}

#[test]
fn empty_input_is_refused() {
    assert_eq!(
        ArchitectureWitness::decode(b""),
        Err(Refusal::Json(Json::UnexpectedEnd))
    );
}

#[test]
fn input_over_the_size_bound_is_refused_before_parsing() {
    let observed = WITNESS_MAXIMUM_BYTES.saturating_add(1);
    assert_eq!(
        ArchitectureWitness::decode(&vec![b'{'; observed]),
        Err(Refusal::ExceedsMaximum {
            maximum: WITNESS_MAXIMUM_BYTES,
            observed
        })
    );
}

/// Breaks the second byte of the fixture's one two-byte character.
#[test]
fn invalid_utf8_is_refused() -> Law {
    let character = only_offset(VIOLATION, "\u{ef}".as_bytes())?;
    let bytes = replaced(VIOLATION, character.saturating_add(1), 1, b"v")?;
    assert_eq!(
        ArchitectureWitness::decode(&bytes),
        Err(Refusal::Json(Json::InvalidUtf8 {
            valid_up_to: character
        }))
    );
    Ok(())
}

#[test]
fn each_structural_spelling_outside_the_profile_is_refused() -> Law {
    let format = b"\"format\":\"keep.architecture.witness\",";
    let twice =
        b"\"format\":\"keep.architecture.witness\",\"format\":\"keep.architecture.witness\",";
    let mutations = [
        swap(CLEAN, b"\"format\":", b"\"format\": ").breaks(
            "no whitespace after a colon",
            9,
            |offset| Refusal::Json(Json::Whitespace { offset }),
        ),
        swap(CLEAN, b",\"format\":", b",\n\"format\":").breaks(
            "no whitespace after a comma",
            1,
            |offset| Refusal::Json(Json::Whitespace { offset }),
        ),
        swap(CLEAN, format, twice).breaks("one member per name", format.len(), |offset| {
            Refusal::Json(Json::MemberDuplicated {
                offset,
                name: "format".to_owned(),
            })
        }),
        swap(
            CLEAN,
            b"\"rule_version\":1,\"violations\":[]",
            b"\"violations\":[],\"rule_version\":1",
        )
        .breaks("ascending member order", 16, |offset| {
            Refusal::Json(Json::MemberOutOfOrder {
                offset,
                name: "rule_version".to_owned(),
            })
        }),
        swap(CLEAN, b"\"violations\":[]", b"\"violations\":[[[]]]").breaks(
            "the nesting bound",
            15,
            |offset| {
                Refusal::Json(Json::DepthExceeded {
                    offset,
                    maximum: JSON_MAXIMUM_DEPTH,
                })
            },
        ),
        swap(CLEAN, b"\"store\"]", b"\"store\",]").breaks("no trailing comma", 8, |offset| {
            Refusal::Json(Json::UnexpectedByte {
                offset,
                found: b']',
            })
        }),
    ];
    Ok(assert_each_is_refused(&mutations, 6)?)
}

/// Replaces the rule version, which starts 15 bytes into its member.
const fn rule_version(replace: &'static [u8]) -> super::mutation::Swap {
    swap(CLEAN, b"\"rule_version\":1,", replace)
}

#[test]
fn each_number_spelling_outside_the_profile_is_refused() -> Law {
    let mutations: [Mutation; 7] = [
        rule_version(b"\"rule_version\":01,").breaks("shortest decimal form", 15, |offset| {
            Refusal::Json(Json::NumberLeadingZero { offset })
        }),
        rule_version(b"\"rule_version\":1.0,").breaks("no fraction", 16, |offset| {
            Refusal::Json(Json::NumberNotUnsignedInteger { offset })
        }),
        rule_version(b"\"rule_version\":1e0,").breaks("no exponent", 16, |offset| {
            Refusal::Json(Json::NumberNotUnsignedInteger { offset })
        }),
        rule_version(b"\"rule_version\":-1,").breaks("no sign", 15, |offset| {
            Refusal::Json(Json::NumberNotUnsignedInteger { offset })
        }),
        rule_version(b"\"rule_version\":9007199254740992,").breaks(
            "the integer maximum",
            15,
            |offset| {
                Refusal::Json(Json::NumberExceedsMaximum {
                    offset,
                    maximum: JSON_MAXIMUM_INTEGER,
                })
            },
        ),
        rule_version(b"\"rule_version\":true,").breaks("no booleans", 15, |offset| {
            Refusal::Json(Json::UnsupportedLiteral { offset })
        }),
        rule_version(b"\"rule_version\":null,").breaks("no null", 15, |offset| {
            Refusal::Json(Json::UnsupportedLiteral { offset })
        }),
    ];
    Ok(assert_each_is_refused(&mutations, 7)?)
}

/// Replaces the name `*`, whose string content starts 8 bytes into its
/// member, and expects the escape there to be refused.
const fn escaped_name(replace: &'static [u8], rule: &'static str) -> Mutation {
    swap(VIOLATION, b"\"name\":\"*\"", replace).breaks(rule, 8, |offset| {
        Refusal::Json(Json::EscapeNotCanonical { offset })
    })
}

#[test]
fn each_string_spelling_outside_the_profile_is_refused() -> Law {
    let mutations = [
        escaped_name(
            b"\"name\":\"\\u002a\"",
            "no escape of a printable character",
        ),
        escaped_name(b"\"name\":\"\\/\"", "no escaped solidus"),
        escaped_name(b"\"name\":\"\\u000a\"", "the short form of a line feed"),
        escaped_name(
            b"\"name\":\"\\u001F\"",
            "lowercase hexadecimal in an escape",
        ),
        escaped_name(b"\"name\":\"\\ud83d\\ude00\"", "no surrogate escapes"),
        swap(VIOLATION, b"\"name\":\"*\"", b"\"name\":\"\x01\"").breaks(
            "escaped control characters",
            8,
            |offset| Refusal::Json(Json::ControlCharacterUnescaped { offset }),
        ),
        swap(VIOLATION, "na\u{ef}ve".as_bytes(), b"na\\u00efve").breaks(
            "no escape of a non-ASCII character",
            2,
            |offset| Refusal::Json(Json::EscapeNotCanonical { offset }),
        ),
    ];
    Ok(assert_each_is_refused(&mutations, 7)?)
}
