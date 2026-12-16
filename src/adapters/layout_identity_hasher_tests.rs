//! Laws for streaming canonical layout identity (#445).
//!
//! Subject: product behavior of the crate-private identity derivation that
//! `ReferenceStore::stage` uses. Size: small; the largest case builds one
//! synthetic 1,048,576-entry layout and hashes its 46,137,520-byte record.
//!
//! Oracle: class 4, differential. `AdmittedLayout::encode_record`
//! materializes the complete canonical record and hashes it with
//! `calculate_layout_id`; that oracle is itself pinned by the golden layout
//! fixtures (`tests/layout_record.rs`, the Worldline durable layout laws).
//! Limitation: both paths share the emitter's field order and the format
//! module's preimage prefix and suffix, so a mistake common to both would
//! agree here; the goldens catch it. What differs, and what this compares, is
//! how the bytes reach the hashes: one contiguous buffer versus a stream into
//! two concurrent states with the checksum handed from one to the other.
//! The calibration law shows the comparison detects a reordered stream.

use std::error::Error;

use allocation_counter::{AllocationInfo, measure};

use super::layout_identity_hasher::{LayoutIdentitySink, layout_id_of};
use super::layout_record_emitter::{LayoutRecordPlan, emit_entry, emit_header};
use crate::{AdmittedLayout, BlobId, BlobLength, LayoutEntryLimit, RegisteredStorageProfile};

type TestResult<T> = Result<T, Box<dyn Error>>;

const PROFILE: RegisteredStorageProfile = RegisteredStorageProfile::FAST_CDC_64K_V1;
const PROTOCOL_MAXIMUM_ENTRIES: usize = 1_048_576;

/// Deterministic xorshift64 stream; the seed is printed by each law's
/// failure message so a counterexample replays exactly.
struct Generator(u64);

impl Generator {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, bound: u64) -> u64 {
        self.next().checked_rem(bound).unwrap_or_default()
    }

    fn digest(&mut self) -> [u8; 32] {
        let mut digest = [0_u8; 32];
        for word in digest.chunks_exact_mut(8) {
            word.copy_from_slice(&self.next().to_be_bytes());
        }
        digest
    }

    /// A lawful chunk length: profile-bounded when nonfinal, `1..=max` when final.
    fn chunk_length(&mut self, is_final: bool) -> TestResult<u32> {
        let minimum = if is_final {
            1
        } else {
            PROFILE.minimum_chunk_length().get()
        };
        let maximum = PROFILE.maximum_chunk_length().get();
        let span = u64::from(maximum.checked_sub(minimum).ok_or("inverted bounds")?);
        let offset = u32::try_from(self.below(span.checked_add(1).ok_or("span")?))?;
        Ok(minimum.checked_add(offset).ok_or("length overflow")?)
    }
}

/// Builds a structurally valid layout with `entry_count` generated entries.
fn generated_layout(entry_count: usize, seed: u64) -> TestResult<AdmittedLayout> {
    let mut generator = Generator(seed);
    let mut coordinates = Vec::with_capacity(entry_count);
    let mut offset = 0_u64;
    for position in 0..entry_count {
        let is_final = position.checked_add(1) == Some(entry_count);
        let length = generator.chunk_length(is_final)?;
        coordinates.push((offset, length, generator.digest()));
        offset = offset.checked_add(u64::from(length)).ok_or("offset")?;
    }
    let target = BlobId::from_validated_parts(BlobLength::new(offset), generator.digest());
    Ok(AdmittedLayout::from_decoded_coordinates(
        target,
        PROFILE,
        entry_count,
        coordinates,
        LayoutEntryLimit::MAXIMUM,
    )?)
}

fn assert_streaming_identity_matches(entry_count: usize, seed: u64) -> TestResult<()> {
    let layout = generated_layout(entry_count, seed)?;
    let expected = layout.encode_record()?.id();
    let observed = layout_id_of(&layout)?;
    assert_eq!(
        observed, expected,
        "streaming identity diverged for {entry_count} entries, seed {seed:#018x}"
    );
    Ok(())
}

#[test]
fn streaming_layout_identity_equals_the_materialized_record_identity() -> TestResult<()> {
    // Specified edge classes: empty, one entry, small counts, and the block
    // boundary at 1,023 / 1,024 / 1,025 entries.
    let specified = [0_usize, 1, 2, 3, 17, 1_023, 1_024, 1_025];
    let mut witnesses = 0_usize;
    for (index, entry_count) in specified.into_iter().enumerate() {
        let seed = 0x9e37_79b9_7f4a_7c15_u64 ^ u64::try_from(index)?;
        assert_streaming_identity_matches(entry_count, seed)?;
        witnesses = witnesses.checked_add(1).ok_or("witness count")?;
    }
    // Generated class: 64 fixed-seed layouts of 0..=4,096 entries.
    let mut counts = Generator(0x5eed_0445_0000_0001);
    for _case in 0..64 {
        let seed = counts.next();
        let entry_count = usize::try_from(counts.below(4_097))?;
        assert_streaming_identity_matches(entry_count, seed)?;
        witnesses = witnesses.checked_add(1).ok_or("witness count")?;
    }
    assert_eq!(witnesses, 72);
    Ok(())
}

#[test]
fn streaming_layout_identity_of_the_largest_admissible_layout_allocates_nothing() -> TestResult<()>
{
    let layout = generated_layout(PROTOCOL_MAXIMUM_ENTRIES, 0x0445_0000_00e0_ffff)?;
    let expected = layout.encode_record()?.id();
    let mut observed = None;
    let allocations = measure(|| {
        observed = Some(layout_id_of(&layout));
    });
    assert_eq!(allocations, AllocationInfo::default());
    assert_eq!(
        observed.ok_or("identity measurement did not run")??,
        expected
    );
    Ok(())
}

#[test]
fn a_reordered_record_stream_names_a_different_identity() -> TestResult<()> {
    // Calibration: the differential above must be able to fail. Streaming
    // the same header and entries with the entries reversed is a wrong
    // record, and the comparison against the materialized record detects it.
    let layout = generated_layout(3, 0x0445_ca11_b4a7_e000)?;
    let expected = layout.encode_record()?.id();
    let plan = LayoutRecordPlan::of(&layout)?;
    let mut sink = LayoutIdentitySink::new();
    emit_header(&mut sink, &layout, plan);
    for entry in layout.entry_view().iter().rev() {
        emit_entry(&mut sink, entry);
    }
    let reordered = sink.finish(plan)?;
    assert_ne!(reordered, expected);
    assert_eq!(layout.canonical_layout_id()?, expected);
    Ok(())
}
