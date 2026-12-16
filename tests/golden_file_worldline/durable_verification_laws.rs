//! Precise verification refusals over the Worldline's durable store.
//!
//! Size: medium; production initialization and publication in an owned sandbox.
//! Oracle: state A and state B bytes and `BlobId`s from `identities.tsv`; the
//! segment pool's digest-named files; the normative v1 record framing.
//! Evidence for `keep.verification.precise-refusal/v1`; delete only with that row.

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use super::durable_corruption_laws::record_checksum;
use super::durable_fixture::{build, policy};
use super::durable_store_bytes::observe;
use super::identity_corpus::{decode_hex, find_case};
use keep::{
    BlobId, CatalogRestartError, CatalogRestartPhase, FilesystemCatalogSnapshot, SegmentReadError,
    SegmentRecordDecodeError, VerificationDepth as Depth, VerificationError,
    VerificationObservation as Observation, VerificationRefusal as Refusal, VerificationReport,
    VerificationSource, VerificationSubject as Subject,
};

type TestResult<T> = Result<T, Box<dyn Error>>;

/// Blob depths this operation supports, written from the documented contract.
const SUPPORTED: [Depth; 5] = [
    Depth::Framing,
    Depth::Checksum,
    Depth::ChunkIdentity,
    Depth::LayoutIdentity,
    Depth::CompleteBlobIdentity,
];

pub(super) struct WorldlineState {
    pub(super) bytes: Vec<u8>,
    pub(super) identity: BlobId,
}

pub(super) fn state(name: &str) -> TestResult<WorldlineState> {
    let case = find_case(name)?;
    Ok(WorldlineState {
        bytes: case.bytes()?,
        identity: case.expected_id()?,
    })
}

pub(super) fn verify_in_store(
    root: &Path,
    blob: BlobId,
    depth: Depth,
) -> TestResult<Result<VerificationReport, VerificationError>> {
    let policy = policy()?;
    Ok(
        match FilesystemCatalogSnapshot::load_for_verification(root, policy) {
            Ok(snapshot) => snapshot.verify_blob(blob, depth),
            Err(refusal) => Err(refusal),
        },
    )
}

#[test]
fn both_worldline_states_verify_at_every_supported_depth_before_mutation() -> TestResult<()> {
    let [a, b] = [state("state-a")?, state("state-b")?];
    let sandbox = build("verify-worldline-golden", &[&a.bytes, &b.bytes])?;
    for blob in [a.identity, b.identity] {
        for depth in SUPPORTED {
            let report = verify_in_store(sandbox.path(), blob, depth)??;
            let claims: Vec<_> = report
                .subjects()
                .iter()
                .map(|claim| (claim.subject(), claim.depth()))
                .collect();
            assert_eq!(
                claims,
                [(Subject::Blob { identity: blob }, depth)],
                "exactly the requested Worldline state at exactly the requested depth"
            );
        }
    }
    Ok(())
}

#[test]
fn a_flipped_payload_byte_refuses_the_whole_store_with_its_exact_record_checksum() -> TestResult<()>
{
    let [a, b] = [state("state-a")?, state("state-b")?];
    let sandbox = build("verify-worldline-flipped", &[&a.bytes, &b.bytes])?;
    let (segment, digest) = sole_segment(sandbox.path())?;
    let mut bytes = fs::read(&segment)?;
    // State A's 26 payload bytes occur once; its v1 record header is 112 bytes.
    let payload = sole_offset(&bytes, &a.bytes)?;
    let record = payload.checked_sub(112).ok_or("payload inside header")?;
    let checksum = payload
        .checked_add(a.bytes.len())
        .ok_or("offset overflow")?;
    let end = checksum.checked_add(32).ok_or("offset overflow")?;
    let observed: [u8; 32] = bytes.get(checksum..end).ok_or("no checksum")?.try_into()?;
    *bytes.get_mut(payload).ok_or("payload absent")? ^= 1;
    let expected = record_checksum(bytes.get(record..checksum).ok_or("no preimage")?)?;
    fs::write(&segment, bytes)?;
    let before = observe(sandbox.path())?;
    // State B's own chunk is intact; the named segment is still refused whole.
    for blob in [a.identity, b.identity] {
        let error = verify_in_store(sandbox.path(), blob, Depth::CompleteBlobIdentity)?
            .err()
            .ok_or("a store with a corrupt segment certified a blob")?;
        let VerificationError::Refused {
            refusal,
            source: Some(source),
        } = error
        else {
            return Err(format!("corruption lost its class or cause: {error:?}").into());
        };
        assert_eq!(
            refusal,
            Refusal::Corrupt {
                subject: Subject::PublishedCatalog,
                expected: Observation::Canonical,
                observed: Observation::Refused,
            }
        );
        assert!(
            matches!(source.as_ref(), VerificationSource::Catalog(CatalogRestartError::Segment { expected: named, source })
                if named.as_bytes() == &digest
                && matches!(source.as_ref(), SegmentReadError::RecordDecode { record_index: 0, offset, source: SegmentRecordDecodeError::ChecksumMismatch { expected: actual_expected, observed: actual_observed } }
                    if usize::try_from(*offset).ok() == Some(record) && actual_expected.as_bytes() == &expected && actual_observed.as_bytes() == &observed)),
            "the exact record checksum cause must survive: {source:?}"
        );
    }
    assert_eq!(
        observe(sandbox.path())?,
        before,
        "refusal must not touch the store"
    );
    Ok(())
}

#[test]
fn a_removed_segment_is_missing_evidence_naming_its_digest() -> TestResult<()> {
    let [a, b] = [state("state-a")?, state("state-b")?];
    let sandbox = build("verify-worldline-missing", &[&a.bytes, &b.bytes])?;
    let (segment, digest) = sole_segment(sandbox.path())?;
    fs::remove_file(segment)?;
    let before = observe(sandbox.path())?;
    let error = verify_in_store(sandbox.path(), a.identity, Depth::CompleteBlobIdentity)?
        .err()
        .ok_or("a store without its segment certified a blob")?;
    assert!(
        matches!(&error, VerificationError::Refused { refusal: Refusal::Missing { subject: Subject::Segment { digest: named } }, source: Some(source) }
            if named.as_bytes() == &digest
            && matches!(source.as_ref(), VerificationSource::Catalog(CatalogRestartError::SegmentIo { phase: CatalogRestartPhase::OpenSegment, source: io, .. })
                if io.kind() == std::io::ErrorKind::NotFound)),
        "absence must be Missing for the named segment, not Corrupt: {error:?}"
    );
    assert_eq!(
        observe(sandbox.path())?,
        before,
        "refusal must not touch the store"
    );
    Ok(())
}

#[test]
fn an_unsupported_blob_depth_refuses_with_the_exact_supported_set() -> TestResult<()> {
    let [a, b] = [state("state-a")?, state("state-b")?];
    let sandbox = build("verify-worldline-unsupported", &[&a.bytes, &b.bytes])?;
    let before = observe(sandbox.path())?;
    for requested in [
        Depth::CatalogReachability,
        Depth::RetentionClosure,
        Depth::SnapshotBinding,
    ] {
        let error = verify_in_store(sandbox.path(), a.identity, requested)?
            .err()
            .ok_or("an unsupported depth was certified")?;
        assert!(
            matches!(&error, VerificationError::Refused { refusal: Refusal::Unsupported { subject: Subject::Blob { identity }, requested: actual, supported }, source: None }
                if *identity == a.identity && *actual == requested && *supported == SUPPORTED),
            "unsupported depth must name the request and the exact supported set: {error:?}"
        );
        assert_eq!(
            observe(sandbox.path())?,
            before,
            "refusal must not touch the store"
        );
    }
    Ok(())
}

/// The store's only segment and the digest its pool file name spells.
pub(super) fn sole_segment(root: &Path) -> TestResult<(PathBuf, [u8; 32])> {
    let mut entries = fs::read_dir(root.join("segments"))?;
    let path = entries.next().ok_or("segment absent")??.path();
    if entries.next().is_some() {
        return Err("the Worldline fixture wrote more than one segment".into());
    }
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .ok_or("segment name is not text")?;
    let digest = decode_hex(stem)?.as_slice().try_into()?;
    Ok((path, digest))
}

fn sole_offset(haystack: &[u8], needle: &[u8]) -> TestResult<usize> {
    let mut found = haystack
        .windows(needle.len())
        .enumerate()
        .filter(|(_, window)| *window == needle)
        .map(|(offset, _)| offset);
    let first = found.next().ok_or("state bytes absent from the segment")?;
    if found.next().is_some() {
        return Err("state bytes occur more than once in the segment".into());
    }
    Ok(first)
}
