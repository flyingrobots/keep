//! Laws for admitting layout entries one at a time (flyingrobots/keep#447).
//!
//! Subject: product behavior of [`LayoutAdmission`] and of
//! `AdmittedLayout::from_entries`, which `from_spans` delegates to.
//!
//! Oracles: the named examples are specified requirements (class 1) taken
//! from the batch check order: entry limit, target cardinality, then for each
//! entry its offset, its profile length (relaxed for the final entry) and its
//! checked end, then the aggregate length. The generated law is differential
//! (class 4) against `validation::validate_entries`, the batch algorithm
//! admission ran before #447, retained unchanged. Both share the per-entry
//! check functions, so a misreading inside one of them would agree on both
//! paths; the class-1 examples here and the decoded-record mutation laws pin
//! those functions independently.

use super::LayoutAdmission;
use crate::layout::admitted::check_entry_limit;
use crate::layout::layout_entry_block_builder::LayoutEntryBlockBuilder;
use crate::layout::validation::validate_entries;
use crate::{
    AdmittedLayout, BlobId, BlobLength, ChunkId, ChunkLength, ChunkOffset, LayoutEntry,
    LayoutEntryLimit, LayoutValidationError, RegisteredStorageProfile,
};

#[path = "layout_admission_cases.rs"]
mod cases;

use cases::{AdmissionCase, CaseGenerator, OutcomeClass, WitnessTally};

const PROFILE: RegisteredStorageProfile = RegisteredStorageProfile::FAST_CDC_64K_V1;
const MINIMUM: u32 = 16_384;
const MAXIMUM: u32 = 262_144;
/// Fixed seed of the reproducible lane; a failure message names it.
const SEED: u64 = 0x4b45_4550_0447_0001;
const GENERATED_CASES: usize = 20_000;

type Outcome = Result<AdmittedLayout, LayoutValidationError>;

fn entry(offset: u64, length: u32) -> LayoutEntry {
    let id = ChunkId::from_validated_parts(ChunkLength::from_validated(length), [0x5a; 32]);
    LayoutEntry::from_validated_parts(ChunkOffset::from_validated(offset), id)
}

const fn target(length: u64) -> BlobId {
    BlobId::from_validated_parts(BlobLength::new(length), [0xa5; 32])
}

fn limit(value: u32) -> Result<LayoutEntryLimit, String> {
    LayoutEntryLimit::new(value).map_err(|error| error.to_string())
}

/// The pre-#447 batch admission: count check, validation, materialization.
///
/// Materialization goes through the same entry-block builder as the paths
/// under test (#448); this law compares refusals, and the builder's own laws
/// check its storage against a plain vector.
fn batch_reference(case: &AdmissionCase) -> Outcome {
    check_entry_limit(case.entries.len(), case.limit)?;
    validate_entries(case.target, PROFILE, &case.entries, case.limit)?;
    let mut entries = LayoutEntryBlockBuilder::new();
    for entry in &case.entries {
        entries
            .push(*entry)
            .map_err(|source| LayoutValidationError::Allocation { source })?;
    }
    let entries = entries
        .finish()
        .map_err(|source| LayoutValidationError::Allocation { source })?;
    Ok(AdmittedLayout::from_validated_blocks(
        case.target,
        PROFILE,
        entries,
    ))
}

/// `from_spans` admission: a counted sequence through the incremental path.
fn counted_admission(case: &AdmissionCase) -> Outcome {
    AdmittedLayout::from_entries(
        case.target,
        PROFILE,
        case.entries.iter().copied(),
        case.limit,
    )
}

/// Streaming admission: entries pushed as a producer learns them.
fn streaming_admission(case: &AdmissionCase) -> Outcome {
    let mut admission = LayoutAdmission::new(PROFILE, case.limit);
    for next in &case.entries {
        admission.push(*next)?;
    }
    admission.finish(case.target)
}

/// What streaming must return: the batch outcome, except that an oversized
/// stream is refused at its first excess entry, which is all it has seen.
fn streaming_expectation(case: &AdmissionCase) -> Result<String, String> {
    let maximum = usize::try_from(case.limit.get()).map_err(|error| error.to_string())?;
    if case.entries.len() > maximum {
        let observed = maximum.checked_add(1).ok_or("limit overflow")?;
        let refusal = LayoutValidationError::EntryLimitExceeded {
            maximum: case.limit.get(),
            observed,
        };
        return Ok(format!("{refusal:?}"));
    }
    projection(&batch_reference(case))
}

/// Exact comparable projection: every refusal field, or the admitted
/// entries together with their canonical record bytes and layout identity.
fn projection(outcome: &Outcome) -> Result<String, String> {
    match outcome {
        Err(refusal) => Ok(format!("{refusal:?}")),
        Ok(layout) => {
            let record = layout.encode_record().map_err(|error| error.to_string())?;
            let identity = layout
                .canonical_layout_id()
                .map_err(|error| error.to_string())?;
            Ok(format!(
                "{layout:?} record={:?} id={identity:?} streamed_id_matches={}",
                record.bytes(),
                identity == record.id()
            ))
        }
    }
}

fn assert_refusal(outcome: &Outcome, expected: &LayoutValidationError) {
    let observed = outcome.as_ref().err().map(|refusal| format!("{refusal:?}"));
    assert_eq!(observed, Some(format!("{expected:?}")));
}

#[test]
fn a_short_nonfinal_entry_refuses_before_a_later_gap() -> Result<(), String> {
    let case = AdmissionCase::new(target(600), vec![entry(0, 100), entry(500, 100)], limit(8)?);
    let expected = LayoutValidationError::ProfileLengthOutOfBounds {
        index: 0,
        minimum: MINIMUM,
        maximum: MAXIMUM,
        observed: 100,
    };
    assert_refusal(&streaming_admission(&case), &expected);
    assert_refusal(&counted_admission(&case), &expected);
    Ok(())
}

#[test]
fn a_gap_refuses_before_the_gapped_entrys_own_length() -> Result<(), String> {
    let gapped = u64::from(MINIMUM).checked_add(1).ok_or("offset overflow")?;
    let entries = vec![entry(0, MINIMUM), entry(gapped, 0)];
    let case = AdmissionCase::new(target(gapped), entries, limit(8)?);
    let expected = LayoutValidationError::Gap {
        index: 1,
        expected: u64::from(MINIMUM),
        observed: gapped,
    };
    assert_refusal(&streaming_admission(&case), &expected);
    Ok(())
}

#[test]
fn target_cardinality_refuses_before_any_entry_refusal() -> Result<(), String> {
    let case = AdmissionCase::new(target(0), vec![entry(7, 0), entry(3, 1)], limit(8)?);
    let expected = LayoutValidationError::EmptyBlobHasEntries { observed: 2 };
    assert_refusal(&streaming_admission(&case), &expected);
    Ok(())
}

#[test]
fn a_short_final_entry_admits_with_the_batch_identity() -> Result<(), String> {
    let entries = vec![entry(0, MINIMUM), entry(u64::from(MINIMUM), 1)];
    let total = u64::from(MINIMUM).checked_add(1).ok_or("length overflow")?;
    let case = AdmissionCase::new(target(total), entries, limit(2)?);
    let streamed = streaming_admission(&case);
    assert!(streamed.is_ok(), "{streamed:?}");
    assert_eq!(projection(&streamed)?, projection(&batch_reference(&case))?);
    Ok(())
}

#[test]
fn streaming_refuses_the_first_entry_beyond_the_limit() -> Result<(), String> {
    let entries = (0_u64..5)
        .map(|position| entry(position.saturating_mul(u64::from(MINIMUM)), MINIMUM))
        .collect();
    let case = AdmissionCase::new(target(5 * u64::from(MINIMUM)), entries, limit(2)?);
    let streamed = LayoutValidationError::EntryLimitExceeded {
        maximum: 2,
        observed: 3,
    };
    let counted = LayoutValidationError::EntryLimitExceeded {
        maximum: 2,
        observed: 5,
    };
    assert_refusal(&streaming_admission(&case), &streamed);
    assert_refusal(&counted_admission(&case), &counted);
    Ok(())
}

#[test]
fn the_push_of_the_first_entry_beyond_the_limit_refuses() -> Result<(), String> {
    let mut admission = LayoutAdmission::new(PROFILE, limit(2)?);
    admission
        .push(entry(0, MINIMUM))
        .map_err(|error| format!("{error:?}"))?;
    admission
        .push(entry(u64::from(MINIMUM), MINIMUM))
        .map_err(|error| format!("{error:?}"))?;
    let third = admission.push(entry(u64::from(MINIMUM).saturating_mul(2), 1));
    let expected = LayoutValidationError::EntryLimitExceeded {
        maximum: 2,
        observed: 3,
    };
    assert_eq!(
        third.err().map(|refusal| format!("{refusal:?}")),
        Some(format!("{expected:?}"))
    );
    Ok(())
}

#[test]
fn incremental_admission_refuses_exactly_as_batch_validation() -> Result<(), String> {
    let mut tally = WitnessTally::default();
    let mut generator = CaseGenerator::new(SEED);
    for number in 0..GENERATED_CASES {
        let case = generator.next_case()?;
        let reference = batch_reference(&case);
        tally.record(OutcomeClass::of(&reference));
        cases::assert_agreement(&case, SEED, number)?;
    }
    tally.assert_every_reachable_class_witnessed();
    Ok(())
}
