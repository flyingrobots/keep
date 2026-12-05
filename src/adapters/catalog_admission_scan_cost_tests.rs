//! Runtime scan-cost laws for catalog admission (`KEEP-CATALOG-004`).
//!
//! Measured quantity: every top-level segment record the record decoder
//! completes on this thread during exactly one `ChecksummedCatalog::admit`
//! call, as a multiset of (logical identity, offset in its segment, complete
//! record length). Expected value: one pass over every supplied segment, that
//! is, each specified payload's record exactly once at its specified offset
//! with length `payload_length + 144`, whatever the entry count, packing, or
//! supply order. Comparing the multiset, not totals, refuses a scan that
//! decodes one record twice and skips another of compensating size. The
//! oracle is the frozen format arithmetic in `packed_chunk_segments`, never a
//! value read back from the meter or from the decoded segments. Inputs are
//! fixed in-memory chunk payloads; no clock, randomness, filesystem, or timing
//! is consulted, so there is no variance.
//!
//! Limits: the meter sees only work that reaches the shared record decoder, on
//! accepted admissions of chunk records up to sixteen records. Calibration and
//! blind spots are recorded in
//! `docs/testing-evidence/catalog-admission-scan-cost.md`.

#[path = "../../tests/catalog/format_oracle.rs"]
mod format_oracle;
mod packed_chunk_segments;

use std::error::Error;

use super::segment_scan_meter::{self, ScannedRecord};
use crate::{
    AdmittedSegment, CanonicalCatalog, CatalogGeneration, ChecksummedCatalog, ChunkId,
    LayoutEntryLimit, SegmentReadPolicy, SegmentRecordIdentity, SegmentRecordLimit,
};
use packed_chunk_segments::{catalog_selecting, payloads, record_length, record_offsets, segment};

type ResultOf<T> = Result<T, Box<dyn Error>>;

/// One admission experiment and the exact logical outcome it must produce.
struct Admission<'case> {
    case: &'case str,
    catalog: &'case [u8],
    segments: &'case [Vec<u8>],
    present: &'case [Vec<u8>],
    absent: &'case [Vec<u8>],
}

#[test]
fn admission_decodes_every_supplied_record_once_under_every_packing() -> ResultOf<()> {
    let all = payloads(12);
    let packings: [&[usize]; 5] = [&[12], &[6, 6], &[1, 3, 8], &[8, 3, 1], &[1; 12]];
    for packing in packings {
        let groups = split(&all, packing)?;
        let expected = one_pass(&groups)?;
        let mut segments = groups
            .iter()
            .map(|group| segment(group))
            .collect::<ResultOf<Vec<_>>>()?;
        for supply in ["packed order", "reversed order"] {
            let case = format!("12 records packed {packing:?} supplied in {supply}");
            let observed = admit(&Admission {
                case: &case,
                catalog: &complete_catalog(&segments)?,
                segments: &segments,
                present: &all,
                absent: &[],
            })?;
            assert_one_pass(&case, &observed, &expected);
            segments.reverse();
        }
    }
    Ok(())
}

#[test]
fn admission_scan_work_grows_only_with_the_supplied_segment_records() -> ResultOf<()> {
    for count in [0_u8, 1, 2, 4, 8, 16] {
        let all = payloads(count);
        let groups: Vec<&[Vec<u8>]> = if all.is_empty() {
            Vec::new()
        } else {
            vec![&all]
        };
        let segments = groups
            .iter()
            .map(|group| segment(group))
            .collect::<ResultOf<Vec<_>>>()?;
        let case = format!("{count} entries over {} segment(s)", segments.len());
        let observed = admit(&Admission {
            case: &case,
            catalog: &complete_catalog(&segments)?,
            segments: &segments,
            present: &all,
            absent: &[],
        })?;
        assert_one_pass(&case, &observed, &one_pass(&groups)?);
    }
    Ok(())
}

#[test]
fn admission_scan_work_over_one_segment_ignores_how_many_entries_name_it() -> ResultOf<()> {
    let all = payloads(8);
    let segments = [segment(&all)?];
    let complete = complete_catalog(&segments)?;
    let offsets = record_offsets(&all)?;
    let expected = one_pass(&[&all])?;
    let selections: [&[usize]; 5] = [
        &[0],
        &[7],
        &[0, 7],
        &[1, 3, 5, 7],
        &[0, 1, 2, 3, 4, 5, 6, 7],
    ];
    for selection in selections {
        let case = format!("entries for records {selection:?} of 8");
        let named = select(&offsets, selection, Membership::Selected)?;
        let observed = admit(&Admission {
            case: &case,
            catalog: &catalog_selecting(&complete, &named)?,
            segments: &segments,
            present: &select(&all, selection, Membership::Selected)?,
            absent: &select(&all, selection, Membership::Unselected)?,
        })?;
        assert_one_pass(&case, &observed, &expected);
    }
    Ok(())
}

/// Requires the decoded records to be exactly the supplied records, each once.
fn assert_one_pass(case: &str, observed: &[ScannedRecord], expected: &[ScannedRecord]) {
    assert!(
        observed == expected,
        "{case}: admission must decode exactly the supplied records, each once; \
         it completed {} record decodes where one pass has {}.\n observed: {observed:?}\n \
         expected: {expected:?}",
        observed.len(),
        expected.len(),
    );
}

/// Specifies one pass over segments holding these payload groups: each record
/// once, at its format-specified offset and length, in the meter's sort order.
fn one_pass(groups: &[&[Vec<u8>]]) -> ResultOf<Vec<ScannedRecord>> {
    let mut expected = Vec::new();
    for group in groups {
        for (payload, offset) in group.iter().zip(record_offsets(group)?) {
            let length = record_length(payload)?;
            expected.push(ScannedRecord::new(identity(payload)?, offset, length));
        }
    }
    expected.sort_unstable();
    Ok(expected)
}

/// Admits once under the meter, checks the exact logical outcome, and returns
/// the record decoding that the single `admit` call performed.
fn admit(admission: &Admission<'_>) -> ResultOf<Vec<ScannedRecord>> {
    let case = admission.case;
    let segments = admit_segments(admission.segments)?;
    let catalog = ChecksummedCatalog::decode(admission.catalog)?;
    let (outcome, observed) = segment_scan_meter::measure(|| catalog.admit(&segments));
    let admitted = outcome?;
    assert_eq!(
        admitted.record_count(),
        u64::try_from(admission.present.len())?,
        "{case}: admitted logical record count"
    );
    for payload in admission.present {
        let record = admitted
            .record(identity(payload)?)
            .ok_or_else(|| format!("{case}: a named record did not resolve"))?;
        assert_eq!(record.payload(), payload, "{case}: resolved payload bytes");
    }
    for payload in admission.absent {
        assert!(
            admitted.record(identity(payload)?).is_none(),
            "{case}: a record no entry names resolved"
        );
    }
    Ok(observed)
}

fn complete_catalog(segments: &[Vec<u8>]) -> ResultOf<Vec<u8>> {
    let admitted = admit_segments(segments)?;
    let catalog = CanonicalCatalog::from_segments(CatalogGeneration::new(1)?, None, &admitted)?;
    Ok(catalog.encoded().to_vec())
}

fn admit_segments(segments: &[Vec<u8>]) -> ResultOf<Vec<AdmittedSegment<'_>>> {
    let policy = SegmentReadPolicy::new(SegmentRecordLimit::MAXIMUM, LayoutEntryLimit::MAXIMUM);
    segments
        .iter()
        .map(|encoded| AdmittedSegment::decode(encoded, policy).map_err(Into::into))
        .collect()
}

fn split<'payloads>(
    payloads: &'payloads [Vec<u8>],
    record_counts: &[usize],
) -> ResultOf<Vec<&'payloads [Vec<u8>]>> {
    let mut remaining = payloads;
    let mut groups = Vec::new();
    for count in record_counts {
        let (group, rest) = remaining
            .split_at_checked(*count)
            .ok_or("packing names more records than the payloads supply")?;
        groups.push(group);
        remaining = rest;
    }
    if remaining.is_empty() {
        return Ok(groups);
    }
    Err("packing leaves payloads outside every segment".into())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Membership {
    Selected,
    Unselected,
}

fn select<T: Clone>(items: &[T], selection: &[usize], keep: Membership) -> ResultOf<Vec<T>> {
    if selection.iter().any(|index| *index >= items.len()) {
        return Err("selection names an index outside the fixture".into());
    }
    Ok(items
        .iter()
        .enumerate()
        .filter(|(index, _item)| selection.contains(index) == (keep == Membership::Selected))
        .map(|(_index, item)| item.clone())
        .collect())
}

fn identity(payload: &[u8]) -> ResultOf<SegmentRecordIdentity> {
    Ok(SegmentRecordIdentity::Chunk(ChunkId::hash_bytes(payload)?))
}
