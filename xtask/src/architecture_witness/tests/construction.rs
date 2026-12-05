//! Construction laws: a witness value exists only inside its bounds.

use std::collections::BTreeSet;

use crate::protocol_admission::RelativePathError;

use super::super::{
    ArchitecturePolicy, ArchitectureWitness, CheckedCommit, ExceptionEntry, KnownLimitation,
    LimitationKind, PolicyDigest, TextRefusal, TreeState, Violation, WITNESS_MAXIMUM_BYTES,
    WitnessError, WitnessField, WitnessFindings,
};
use super::{FIXTURE_COMMIT, Law, main_parts};

const fn text(field: WitnessField, refusal: TextRefusal) -> WitnessError {
    WitnessError::Text { field, refusal }
}

#[test]
fn a_violation_path_may_hold_non_ascii_characters() -> Law {
    let violation = Violation::new("src/store/\u{6f22}\u{5b57}/\u{1f600}.rs", "Catalog")?;
    assert_eq!(violation.file(), "src/store/\u{6f22}\u{5b57}/\u{1f600}.rs");
    Ok(())
}

#[test]
fn a_violation_path_over_its_bound_is_refused() {
    let long = format!("src/{}", "a".repeat(1_021));
    assert_eq!(
        Violation::new(&long, "Catalog"),
        Err(text(
            WitnessField::ViolationFile,
            TextRefusal::TooLong {
                maximum: 1_024,
                observed: 1_025
            }
        ))
    );
}

#[test]
fn a_violation_name_over_its_bound_is_refused() {
    assert_eq!(
        Violation::new("src/store.rs", &"N".repeat(256)),
        Err(text(
            WitnessField::ViolationName,
            TextRefusal::TooLong {
                maximum: 255,
                observed: 256
            }
        ))
    );
}

#[test]
fn an_exception_path_with_a_current_directory_segment_is_refused() {
    assert_eq!(
        ExceptionEntry::new(
            "src/./store.rs",
            "Catalog",
            "o",
            "o/r#1",
            "docs/adr/0001-a.md"
        ),
        Err(WitnessError::Path {
            field: WitnessField::ExceptionFile,
            refusal: RelativePathError::DotSegment
        })
    );
}

#[test]
fn a_limitation_fixture_with_a_control_character_is_refused() {
    assert_eq!(
        KnownLimitation::new("corpus/v1", "alias\u{7f}", LimitationKind::CannotEnforce),
        Err(text(
            WitnessField::LimitationFixture,
            TextRefusal::ControlCharacter
        ))
    );
}

#[test]
fn a_sha256_commit_name_is_admitted() -> Law {
    let commit = CheckedCommit::new(&"0f".repeat(32), TreeState::Clean)?;
    assert_eq!(commit.commit().len(), 64);
    Ok(())
}

#[test]
fn an_abbreviated_commit_name_is_refused() {
    assert_eq!(
        CheckedCommit::new("99f8084e", TreeState::Clean),
        Err(text(
            WitnessField::Commit,
            TextRefusal::HexLength { observed: 8 }
        ))
    );
}

/// Oracle: the lowercase hexadecimal of bytes 0x00 to 0x1f, written out.
#[test]
fn a_digest_renders_its_bytes_as_lowercase_hexadecimal() -> Law {
    let mut bytes = [0_u8; 32];
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::try_from(index)?;
    }
    assert_eq!(
        PolicyDigest::from_bytes(bytes).as_hex(),
        "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f"
    );
    Ok(())
}

/// A witness with 1,386 violations and a checker version of the given
/// length.
///
/// Each violation here encodes to 43 bytes, and every one after the first
/// adds a comma. With no limitations and a five-character checker version
/// the record is 61,424 bytes, so a version of 21 characters lands exactly
/// on the bound of 61,440 and one of 22 lands one byte over it.
fn witness_near_the_bound(
    version_length: usize,
) -> Result<ArchitectureWitness, Box<dyn std::error::Error>> {
    let mut violations = BTreeSet::new();
    for index in 0..1_386 {
        violations.insert(Violation::new(
            &format!("src/store/f{index:04}.rs"),
            "Name",
        )?);
    }
    let policy = ArchitecturePolicy::new(main_parts())?;
    Ok(ArchitectureWitness::new(
        CheckedCommit::new(FIXTURE_COMMIT, TreeState::Clean)?,
        &"7".repeat(version_length),
        &policy,
        WitnessFindings {
            violations,
            ..WitnessFindings::default()
        },
    )?)
}

#[test]
fn a_witness_one_byte_over_the_size_bound_is_refused_at_construction() {
    let refused = witness_near_the_bound(22).map_err(|error| error.to_string());
    assert_eq!(
        refused,
        Err(WitnessError::EncodedTooLarge {
            maximum: WITNESS_MAXIMUM_BYTES,
            observed: WITNESS_MAXIMUM_BYTES.saturating_add(1)
        }
        .to_string())
    );
}

#[test]
fn a_witness_exactly_at_the_size_bound_is_admitted_and_decodes() -> Law {
    let witness = witness_near_the_bound(21)?;
    let bytes = witness.to_canonical_json();
    assert_eq!(bytes.len(), WITNESS_MAXIMUM_BYTES);
    assert_eq!(ArchitectureWitness::decode(&bytes), Ok(witness));
    Ok(())
}
