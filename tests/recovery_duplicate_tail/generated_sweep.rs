//! Exhaustive bounded sweep of record sequences and incomplete tails.
//!
//! Sequences of zero to three records are drawn from the two distinct
//! canonical records of the one-zero bundle segment. Each sequence is followed
//! by no tail, every proper prefix of each record, or every proper prefix of
//! the canonical seal. Enumeration is finite and ordered; a failure names its
//! sequence and tail, which replay it without a seed.

use std::error::Error;

use keep::{
    RecoverySegmentTruncation, RecoveryStage, RecoveryStageDiscardPlanError,
    RecoveryStageDiscardReason, SegmentReadPolicy, SegmentRecordHeader, SegmentRecordIdentity,
    classify_recovery_segment_stage,
};

use super::planning_laws::{DiscardRoute, discard_route};
use super::stage_outcome::{DuplicateCoordinates, StageOutcome, stage_outcome};
use super::support;

const BUNDLE_SEGMENT_HEX: &str =
    include_str!("../../conformance/segment-store/v1/one-zero-bundle-segment.hex");
const HEADER_LENGTH: usize = 64;
const RECORD_HEADER_LENGTH: usize = 112;
const SEAL_LENGTH: usize = 128;
const SEAL_MAGIC_LENGTH: usize = 16;
const LONGEST_SEQUENCE: usize = 3;

/// Canonical parts of the bundle segment, split by the v1 layout alone.
struct Corpus {
    header: Vec<u8>,
    records: Vec<Vec<u8>>,
    identities: Vec<SegmentRecordIdentity>,
    seal: Vec<u8>,
}

#[derive(Clone, Copy, Debug)]
enum Tail {
    Absent,
    RecordPrefix { record: usize, length: usize },
    SealPrefix { length: usize },
}

#[derive(Debug)]
struct Case {
    sequence: Vec<usize>,
    tail: Tail,
}

/// Counts of each expected outcome class, so the sweep cannot pass vacuously.
#[derive(Debug, Eq, PartialEq)]
struct Witnesses {
    duplicate: usize,
    truncated: usize,
    reusable: usize,
}

// Size: small. Oracle: the position model in `expected`, written from
// KEEP-RECOVERY-010 and the v1 layout without calling the classifier. A
// repeated record refuses with its first two positions whatever follows; a
// sequence without repeats keeps its exact truncation or reusable state.
// Witnesses: 10 of the 15 sequences repeat a record and each meets 635 tails;
// the other 5 meet 634 incomplete tails and one absent tail.
#[test]
fn every_incomplete_tail_preserves_duplicate_refusal_and_exact_truncation()
-> Result<(), Box<dyn Error>> {
    let corpus = corpus()?;
    let mut outcomes = Vec::new();
    for case in cases(&corpus)? {
        let bytes = encode(&corpus, &case)?;
        let expected = expected(&corpus, &case)?;
        let observed = stage_outcome(classify_recovery_segment_stage(
            &bytes,
            SegmentReadPolicy::MAXIMUM,
        ));
        assert_eq!(observed, expected, "replay: {case:?}");
        outcomes.push(expected);
    }
    assert_eq!(
        Witnesses::of(&outcomes),
        Witnesses {
            duplicate: 6350,
            truncated: 3170,
            reusable: 5,
        }
    );
    Ok(())
}

// Size: small. Oracle: the same position model, carried through fingerprint,
// admission, assessment and planning. Only an exact truncation of a sequence
// without repeats may yield a discard plan, and its reason is that truncation.
#[test]
fn every_incomplete_tail_yields_a_discard_plan_only_without_duplicates()
-> Result<(), Box<dyn Error>> {
    let corpus = corpus()?;
    let mut outcomes = Vec::new();
    for case in cases(&corpus)? {
        let bytes = encode(&corpus, &case)?;
        let expected = expected(&corpus, &case)?;
        assert_eq!(
            discard_route(&bytes)?,
            expected_route(&expected),
            "replay: {case:?}"
        );
        outcomes.push(expected);
    }
    assert_eq!(
        Witnesses::of(&outcomes),
        Witnesses {
            duplicate: 6350,
            truncated: 3170,
            reusable: 5,
        }
    );
    Ok(())
}

impl Witnesses {
    fn of(outcomes: &[StageOutcome]) -> Self {
        let count = |class: fn(&StageOutcome) -> bool| {
            outcomes.iter().filter(|outcome| class(outcome)).count()
        };
        Self {
            duplicate: count(|outcome| matches!(outcome, StageOutcome::Duplicate(_))),
            truncated: count(|outcome| matches!(outcome, StageOutcome::Truncated(_))),
            reusable: count(|outcome| matches!(outcome, StageOutcome::Reusable { .. })),
        }
    }
}

fn expected_route(expected: &StageOutcome) -> DiscardRoute {
    match expected {
        StageOutcome::Truncated(truncation) => {
            DiscardRoute::Planned(RecoveryStageDiscardReason::Segment(*truncation))
        }
        StageOutcome::Reusable { .. } => {
            DiscardRoute::Unplannable(RecoveryStageDiscardPlanError::NotTruncated {
                stage: RecoveryStage::Segment,
            })
        }
        refused => DiscardRoute::AssessmentRefused(refused.clone()),
    }
}

/// Splits the bundle by the record-length field at record offset 32.
fn corpus() -> Result<Corpus, Box<dyn Error>> {
    let segment = support::decode_hex(BUNDLE_SEGMENT_HEX.trim())?;
    let seal_start = segment
        .len()
        .checked_sub(SEAL_LENGTH)
        .ok_or("bundle lacks its seal")?;
    let mut records = Vec::new();
    let mut identities = Vec::new();
    let mut offset = HEADER_LENGTH;
    while offset < seal_start {
        let rest = segment.get(offset..seal_start).ok_or("record start")?;
        let field = rest.get(32..40).ok_or("record lacks its length field")?;
        let length = usize::try_from(u64::from_be_bytes(field.try_into()?))?;
        let record = rest.get(..length).ok_or("record exceeds the bundle")?;
        let header = record
            .get(..RECORD_HEADER_LENGTH)
            .ok_or("record lacks its header")?;
        identities.push(SegmentRecordHeader::decode(header)?.identity());
        records.push(record.to_vec());
        offset = offset.checked_add(length).ok_or("record offset overflow")?;
    }
    Ok(Corpus {
        header: segment.get(..HEADER_LENGTH).ok_or("header")?.to_vec(),
        records,
        identities,
        seal: segment.get(seal_start..).ok_or("seal")?.to_vec(),
    })
}

fn cases(corpus: &Corpus) -> Result<Vec<Case>, Box<dyn Error>> {
    let tails = tails(corpus);
    let mut cases = Vec::new();
    let mut sequences = vec![Vec::new()];
    for _length in 0..=LONGEST_SEQUENCE {
        for sequence in &sequences {
            cases.extend(tails.iter().map(|&tail| Case {
                sequence: sequence.clone(),
                tail,
            }));
        }
        sequences = extended(&sequences, corpus.records.len());
    }
    if corpus.records.len() != 2 {
        return Err("the witness counts assume two distinct bundle records".into());
    }
    Ok(cases)
}

/// Every sequence one record longer than a given sequence.
fn extended(sequences: &[Vec<usize>], record_count: usize) -> Vec<Vec<usize>> {
    sequences
        .iter()
        .flat_map(|sequence| {
            (0..record_count).map(move |record| {
                let mut longer = sequence.clone();
                longer.push(record);
                longer
            })
        })
        .collect()
}

fn tails(corpus: &Corpus) -> Vec<Tail> {
    let mut tails = vec![Tail::Absent];
    for (record, bytes) in corpus.records.iter().enumerate() {
        tails.extend((1..bytes.len()).map(|length| Tail::RecordPrefix { record, length }));
    }
    tails.extend((1..SEAL_LENGTH).map(|length| Tail::SealPrefix { length }));
    tails
}

fn encode(corpus: &Corpus, case: &Case) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut bytes = corpus.header.clone();
    for &record in &case.sequence {
        bytes.extend_from_slice(corpus.records.get(record).ok_or("unknown record")?);
    }
    let tail = match case.tail {
        Tail::Absent => &[][..],
        Tail::RecordPrefix { record, length } => corpus
            .records
            .get(record)
            .and_then(|bytes| bytes.get(..length))
            .ok_or("unknown record prefix")?,
        Tail::SealPrefix { length } => corpus.seal.get(..length).ok_or("unknown seal prefix")?,
    };
    bytes.extend_from_slice(tail);
    Ok(bytes)
}

/// Offsets of each record in a sequence, then the offset where its tail starts.
fn offsets(corpus: &Corpus, sequence: &[usize]) -> Result<Vec<u64>, Box<dyn Error>> {
    let mut offsets = vec![u64::try_from(HEADER_LENGTH)?];
    for &record in sequence {
        let length = corpus.records.get(record).ok_or("unknown record")?.len();
        let last = offsets.last().copied().ok_or("offsets are never empty")?;
        offsets.push(
            last.checked_add(u64::try_from(length)?)
                .ok_or("offset overflow")?,
        );
    }
    Ok(offsets)
}

/// Position model of the classification contract.
fn expected(corpus: &Corpus, case: &Case) -> Result<StageOutcome, Box<dyn Error>> {
    let offsets = offsets(corpus, &case.sequence)?;
    if let Some(duplicate) = first_repeat(corpus, &case.sequence, &offsets)? {
        return Ok(StageOutcome::Duplicate(duplicate));
    }
    let record_index = u32::try_from(case.sequence.len())?;
    let offset = offsets.last().copied().ok_or("offsets are never empty")?;
    let tail_header = |observed| RecoverySegmentTruncation::TailHeader {
        record_index,
        offset,
        required: RECORD_HEADER_LENGTH,
        observed,
    };
    Ok(StageOutcome::Truncated(match case.tail {
        Tail::Absent => {
            return Ok(StageOutcome::Reusable {
                record_count: record_index,
                length: offset,
            });
        }
        Tail::RecordPrefix { length, .. } if length < RECORD_HEADER_LENGTH => tail_header(length),
        Tail::RecordPrefix { record, length } => RecoverySegmentTruncation::Record {
            record_index,
            offset,
            expected: u64::try_from(corpus.records.get(record).ok_or("unknown record")?.len())?,
            observed: length,
        },
        Tail::SealPrefix { length } if length < SEAL_MAGIC_LENGTH => tail_header(length),
        Tail::SealPrefix { length } => RecoverySegmentTruncation::Seal {
            offset,
            required: SEAL_LENGTH,
            observed: length,
        },
    }))
}

/// The first two positions of a repeated record, if any record repeats.
///
/// Sequences here hold at most three of two records, so at most one record
/// repeats and its first two positions are the only lawful report.
fn first_repeat(
    corpus: &Corpus,
    sequence: &[usize],
    offsets: &[u64],
) -> Result<Option<DuplicateCoordinates>, Box<dyn Error>> {
    for (duplicate, record) in sequence.iter().enumerate() {
        let Some(first) = sequence.iter().position(|earlier| earlier == record) else {
            continue;
        };
        if first < duplicate {
            return Ok(Some(DuplicateCoordinates {
                identity: *corpus.identities.get(*record).ok_or("unknown record")?,
                first_index: u32::try_from(first)?,
                duplicate_index: u32::try_from(duplicate)?,
                first_offset: *offsets.get(first).ok_or("missing offset")?,
                duplicate_offset: *offsets.get(duplicate).ok_or("missing offset")?,
            }));
        }
    }
    Ok(None)
}
