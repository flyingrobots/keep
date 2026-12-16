//! A corrupt chunk that no read selects still refuses the durable snapshot pin.
//!
//! Size: medium; production initialization and publication in an owned
//! filesystem namespace, then byte rewrites of the sealed segment file.
//! Ceilings: admitted resources are one process, no spawned threads, the
//! owned filesystem namespace and no network. No per-test time or memory cap
//! is enforced and none is proposed: `cargo test` is the runner, no sandbox
//! confines these laws, and no measurement on an execution profile exists to
//! set a number from. The suite has no latency budget. Each of these is a gap
//! for these five laws: flyingrobots/keep#180 owns the resource profile
//! (deadlines, memory limits, suite latency) for the golden laws, and
//! flyingrobots/keep#238 owns the decision on the sandbox mechanism.
//! Oracle: the normative v1 record framing, an independently assembled record
//! checksum preimage, and `ChunkId::hash_bytes` over the altered payload.
//! Source implies: pinning decodes every record of every catalog-named segment
//! (`catalog_restart_segments.rs`, `segment_identity_index.rs`) and admission
//! hashes each chunk payload against its identity (`segment_record_admission.rs`),
//! so a pin refuses before any read selects a chunk.
//! Observed: the pin refuses with the exact record coordinates, and a read of
//! blob A, whose bytes are intact, refuses with the same refusal and writes no
//! byte. A raw flip is a checksum refusal; a payload
//! rewritten under a recomputed checksum is a chunk identity refusal.
//! With chunk admission disabled the pin still refuses, at the segment seal's
//! digest; that backstop is not what these laws assert.
//! Delete when durable snapshot pinning stops admitting whole segments or a
//! stronger corruption law subsumes these cases.

use std::error::Error;
use std::fs;
use std::path::PathBuf;

use super::durable_corruption_laws::record_checksum;
use super::durable_fixture::{build, identify, policy};
use super::durable_sandbox::TestDirectory;
use keep::{
    ByteLength, ByteOffset, ByteRange, CatalogRestartError, ChunkId, DurableOutcome, DurableStore,
    DurableStoreError, FilesystemRetentionSnapshotError, ReaderAttemptLimit, SegmentReadError,
    SegmentRecordAdmissionError, SegmentRecordDecodeError, SegmentRecordHeader,
    SegmentRecordIdentity, StoreExpectation,
};

type TestResult<T> = Result<T, Box<dyn Error>>;

const BLOB_A: &[u8] = b"blob A is intact and the only blob read";
const BLOB_B: &[u8] = b"blob B holds the altered chunk";
// The v1 grammar fixes the segment header at 64 bytes, the record header at 112
// and the record checksum at 32.
const SEGMENT_HEADER: usize = 64;
const RECORD_HEADER: usize = 112;
const CHECKSUM: usize = 32;

/// Where blob B's chunk record sits among the segment's records.
#[derive(Clone, Copy)]
enum Placement {
    AlteredFirst,
    AlteredLast,
}

impl Placement {
    /// The record index blob B's chunk must occupy. Each blob writes its chunk
    /// record and then its layout record, so a chunk staged second sits at 2.
    const fn record_index(self) -> u32 {
        match self {
            Self::AlteredFirst => 0,
            Self::AlteredLast => 2,
        }
    }
}

/// Blob B's chunk record located in the sealed segment file.
struct Located {
    sandbox: TestDirectory,
    segment: PathBuf,
    bytes: Vec<u8>,
    record_index: u32,
    offset: usize,
    payload_length: usize,
    chunk: ChunkId,
}

impl Located {
    fn payload_offset(&self) -> TestResult<usize> {
        Ok(self
            .offset
            .checked_add(RECORD_HEADER)
            .ok_or("payload offset overflow")?)
    }

    fn checksum_offset(&self) -> TestResult<usize> {
        Ok(self
            .payload_offset()?
            .checked_add(self.payload_length)
            .ok_or("checksum offset overflow")?)
    }
}

fn locate(name: &str, placement: Placement) -> TestResult<Located> {
    let contents: [&[u8]; 2] = match placement {
        Placement::AlteredFirst => [BLOB_B, BLOB_A],
        Placement::AlteredLast => [BLOB_A, BLOB_B],
    };
    let sandbox = build(name, &contents)?;
    let identified = identify(BLOB_B)?;
    let [span] = identified.spans.as_slice() else {
        return Err("blob B must be one chunk".into());
    };
    let chunk = span.id();
    let mut segments = fs::read_dir(sandbox.path().join("segments"))?;
    let segment = segments.next().ok_or("segment absent")??.path();
    if segments.next().is_some() {
        return Err("the store must hold exactly one segment file".into());
    }
    let bytes = fs::read(&segment)?;
    let mut offset = SEGMENT_HEADER;
    for record_index in 0_u32..4 {
        let end = offset.checked_add(RECORD_HEADER).ok_or("header overflow")?;
        let header = SegmentRecordHeader::decode(bytes.get(offset..end).ok_or("header absent")?)?;
        let payload_length = usize::try_from(header.payload_length().get())?;
        if header.identity() == SegmentRecordIdentity::Chunk(chunk) {
            if record_index != placement.record_index() {
                let expected = placement.record_index();
                return Err(
                    format!("blob B's chunk is record {record_index}, not {expected}").into(),
                );
            }
            return Ok(Located {
                sandbox,
                segment,
                bytes,
                record_index,
                offset,
                payload_length,
                chunk,
            });
        }
        offset = offset
            .checked_add(usize::try_from(header.record_length().get())?)
            .ok_or("record offset overflow")?;
    }
    Err("blob B's chunk record absent".into())
}

fn pin_refusal(located: &Located) -> TestResult<SegmentReadError> {
    let store = DurableStore::open(
        located.sandbox.path(),
        policy()?,
        ReaderAttemptLimit::DEFAULT,
        StoreExpectation::NoExpectation,
    )?;
    let failure = store.snapshot().err().ok_or("corrupt segment pinned")?;
    let mut output = vec![0xAB];
    let read = store.read_range(identify(BLOB_A)?.target, whole_a()?, &mut output);
    let pinned = segment_refusal(failure)?;
    let Err(DurableOutcome::Store(read_failure)) = read else {
        return Err(format!("blob A read did not refuse at its pin: {read:?}").into());
    };
    let read_refusal = segment_refusal(read_failure)?;
    assert_eq!(
        format!("{read_refusal:?}"),
        format!("{pinned:?}"),
        "a read of blob A must refuse with the same segment refusal as the pin"
    );
    assert_eq!(output, [0xAB], "no byte of blob A may be written");
    Ok(pinned)
}

fn segment_refusal(failure: DurableStoreError) -> TestResult<SegmentReadError> {
    match failure {
        DurableStoreError::Snapshot(snapshot) => match *snapshot {
            FilesystemRetentionSnapshotError::Catalog {
                source: CatalogRestartError::Segment { source, .. },
            } => Ok(*source),
            other => Err(format!("unexpected snapshot refusal: {other:?}").into()),
        },
        other => Err(format!("unexpected store refusal: {other:?}").into()),
    }
}

fn whole_a() -> TestResult<ByteRange> {
    let length = u64::try_from(BLOB_A.len())?;
    Ok(ByteRange::new(ByteOffset::new(0), ByteLength::new(length))?)
}

fn raw_flip_refuses_the_pin(name: &str, placement: Placement) -> TestResult<()> {
    let mut located = locate(name, placement)?;
    let (payload, checksum) = (located.payload_offset()?, located.checksum_offset()?);
    let checksum_end = checksum
        .checked_add(CHECKSUM)
        .ok_or("checksum end overflow")?;
    let stored: [u8; 32] = located
        .bytes
        .get(checksum..checksum_end)
        .ok_or("checksum absent")?
        .try_into()?;
    *located.bytes.get_mut(payload).ok_or("payload absent")? ^= 1;
    let covered = located
        .bytes
        .get(located.offset..checksum)
        .ok_or("preimage absent")?;
    let recomputed = record_checksum(covered)?;
    fs::write(&located.segment, &located.bytes)?;
    let refusal = pin_refusal(&located)?;
    let expected_offset = u64::try_from(located.offset)?;
    assert!(
        matches!(&refusal, SegmentReadError::RecordDecode { record_index, offset,
            source: SegmentRecordDecodeError::ChecksumMismatch { expected, observed } }
            if *record_index == located.record_index && *offset == expected_offset
                && expected.as_bytes() == &recomputed && observed.as_bytes() == &stored),
        "an unselected raw flip must refuse the pin with exact checksum coordinates: {refusal:?}"
    );
    Ok(())
}

fn rewritten_payload_refuses_the_pin(name: &str, placement: Placement) -> TestResult<()> {
    let mut located = locate(name, placement)?;
    let (payload, checksum) = (located.payload_offset()?, located.checksum_offset()?);
    let checksum_end = checksum
        .checked_add(CHECKSUM)
        .ok_or("checksum end overflow")?;
    *located.bytes.get_mut(payload).ok_or("payload absent")? ^= 1;
    let altered = ChunkId::hash_bytes(
        located
            .bytes
            .get(payload..checksum)
            .ok_or("payload absent")?,
    )?;
    let covered = located
        .bytes
        .get(located.offset..checksum)
        .ok_or("preimage absent")?;
    let valid = record_checksum(covered)?;
    located
        .bytes
        .get_mut(checksum..checksum_end)
        .ok_or("checksum absent")?
        .copy_from_slice(&valid);
    fs::write(&located.segment, &located.bytes)?;
    let refusal = pin_refusal(&located)?;
    let expected_offset = u64::try_from(located.offset)?;
    assert!(
        matches!(&refusal, SegmentReadError::RecordAdmission { record_index, offset,
            source: SegmentRecordAdmissionError::ChunkIdentityMismatch { expected, observed } }
            if *record_index == located.record_index && *offset == expected_offset
                && *expected == located.chunk && *observed == altered),
        "an unselected chunk under a valid checksum must refuse the pin by identity: {refusal:?}"
    );
    Ok(())
}

#[test]
fn an_unselected_raw_flip_in_the_first_record_refuses_the_pin() -> TestResult<()> {
    raw_flip_refuses_the_pin("durable-unselected-flip-first", Placement::AlteredFirst)
}

#[test]
fn an_unselected_raw_flip_in_a_later_record_refuses_the_pin() -> TestResult<()> {
    raw_flip_refuses_the_pin("durable-unselected-flip-last", Placement::AlteredLast)
}

#[test]
fn an_unselected_chunk_under_a_valid_checksum_in_the_first_record_refuses_the_pin() -> TestResult<()>
{
    rewritten_payload_refuses_the_pin("durable-unselected-identity-first", Placement::AlteredFirst)
}

#[test]
fn an_unselected_chunk_under_a_valid_checksum_in_a_later_record_refuses_the_pin() -> TestResult<()>
{
    rewritten_payload_refuses_the_pin("durable-unselected-identity-last", Placement::AlteredLast)
}

#[test]
fn the_same_uncorrupted_store_pins_and_reads_blob_a() -> TestResult<()> {
    let located = locate("durable-unselected-control", Placement::AlteredFirst)?;
    let store = DurableStore::open(
        located.sandbox.path(),
        policy()?,
        ReaderAttemptLimit::DEFAULT,
        StoreExpectation::NoExpectation,
    )?;
    let snapshot = store.snapshot()?;
    let mut output = Vec::new();
    let _receipt = snapshot.read_range(identify(BLOB_A)?.target, whole_a()?, &mut output)?;
    assert_eq!(output, BLOB_A);
    Ok(())
}
