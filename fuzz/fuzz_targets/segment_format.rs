#![no_main]

//! This target owns nested immutable-segment format parser fuzzing.

use keep::{
    AdmittedSegment, ChecksummedSegmentRecord, LayoutEntryLimit, SegmentHeader, SegmentReadPolicy,
    SegmentRecordHeader, SegmentRecordLimit, SegmentSeal,
};
use keep::{RecoverySegmentStage, RecoverySegmentTruncation, classify_recovery_segment_stage};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    let Some((&selector, input)) = bytes.split_first() else {
        return;
    };
    match selector {
        0 => header(input),
        1 => record_header(input),
        2 => record(input),
        3 => seal(input),
        5 => recovery(input),
        _ => segment(input),
    }
});

fn header(input: &[u8]) {
    if let Ok(header) = SegmentHeader::decode(input) {
        assert_eq!(header.encode().as_slice(), input);
    }
}

fn record_header(input: &[u8]) {
    if let Ok(header) = SegmentRecordHeader::decode(input) {
        assert_eq!(header.encode().as_slice(), input);
    }
}

fn record(input: &[u8]) {
    if let Ok(record) = ChecksummedSegmentRecord::decode(input) {
        let _admitted = record.admit(LayoutEntryLimit::MAXIMUM);
    }
}

fn seal(input: &[u8]) {
    let Some(prefix_length) = input.len().checked_sub(SegmentSeal::ENCODED_LENGTH) else {
        return;
    };
    let Some(prefix) = input.get(..prefix_length) else {
        return;
    };
    let Some(encoded) = input.get(prefix_length..) else {
        return;
    };
    if let Ok(seal) = SegmentSeal::decode(prefix, encoded) {
        assert_eq!(seal.encode().as_slice(), encoded);
    }
}

fn segment(input: &[u8]) {
    let policy = SegmentReadPolicy::new(SegmentRecordLimit::MAXIMUM, LayoutEntryLimit::MAXIMUM);
    if let Ok(segment) = AdmittedSegment::decode(input, policy) {
        assert_eq!(segment.encoded(), input);
        assert_eq!(
            u32::try_from(segment.records().count()),
            Ok(segment.record_count())
        );
    }
}

fn recovery(input: &[u8]) {
    let Ok(RecoverySegmentStage::Truncated(truncation)) =
        classify_recovery_segment_stage(input, SegmentReadPolicy::MAXIMUM)
    else {
        return;
    };
    match truncation {
        RecoverySegmentTruncation::Header { .. } => {}
        RecoverySegmentTruncation::TailHeader { offset, .. }
        | RecoverySegmentTruncation::Record { offset, .. } => {
            let _tail = tail_after_reusable_prefix(input, offset);
        }
        RecoverySegmentTruncation::Seal {
            offset,
            required,
            observed,
        } => {
            let tail = tail_after_reusable_prefix(input, offset);
            assert_eq!(tail.len(), observed);
            assert_eq!(required, 128);
            assert!(observed < required);
            fixed_fields(tail);
        }
    }
}

/// Splits a truncated stage at its boundary and returns the incomplete tail.
///
/// A truncation is discardable, so the bytes before it must themselves be a
/// lawful reusable prefix: an incomplete tail cannot excuse duplicate or
/// otherwise refused records (#173).
fn tail_after_reusable_prefix(input: &[u8], offset: u64) -> &[u8] {
    let split = usize::try_from(offset)
        .ok()
        .and_then(|offset| input.split_at_checked(offset));
    assert!(
        split.is_some(),
        "truncation offset must be within supplied bytes"
    );
    let Some((prefix, tail)) = split else {
        return &[];
    };
    assert!(
        matches!(
            classify_recovery_segment_stage(prefix, SegmentReadPolicy::MAXIMUM),
            Ok(RecoverySegmentStage::Reusable(_))
        ),
        "bytes before a truncation must be a reusable prefix"
    );
    tail
}

fn fixed_fields(tail: &[u8]) {
    // Specified bytes, independent of the production validator/constants.
    for (offset, expected) in [
        (16, &[0, 1][..]),
        (18, &[0, 0][..]),
        (20, &[0, 128][..]),
        (22, &[0, 0][..]),
        (28, &[0, 0, 0, 0][..]),
        (56, &[1, 1, 0, 0, 0, 0, 0, 0][..]),
    ] {
        if let Some(available) = tail.get(offset..) {
            for (actual, canonical) in available.iter().zip(expected) {
                assert_eq!(
                    actual, canonical,
                    "discardable seal contradicts fixed field at {offset}"
                );
            }
        }
    }
}
