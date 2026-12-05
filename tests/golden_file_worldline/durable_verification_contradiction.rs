//! A correctly framed layout that contradicts its chunks refuses only its blob.
//!
//! Size: medium; production initialization and publication in an owned sandbox.
//! Oracle: state A's `BlobId` from `identities.tsv` is claimed over state A's
//! bytes with one byte flipped, whose identity the independent `blake3` crate
//! derives under the frozen v1 identity preimage. Evidence for
//! `keep.verification.precise-refusal/v1`; delete only with that row.

use std::error::Error;

use super::durable_fixture::{build_contradicting, identify};
use super::durable_store_bytes::observe;
use super::durable_verification_laws::{state, verify_in_store};
use keep::{
    BlobId, RetentionClosureVerificationError as Closure, VerificationDepth as Depth,
    VerificationError, VerificationObservation as Observation, VerificationRefusal as Refusal,
    VerificationSource, VerificationSubject as Subject,
};

type TestResult<T> = Result<T, Box<dyn Error>>;

#[test]
fn a_layout_contradicting_its_chunks_refuses_that_blob_with_both_identities() -> TestResult<()> {
    let [a, b] = [state("state-a")?, state("state-b")?];
    let mut realized = a.bytes.clone();
    *realized.first_mut().ok_or("state A is empty")? ^= 1;
    let observed = independent_identity(&realized)?;
    let sandbox = build_contradicting(
        "verify-worldline-contradiction",
        a.identity,
        &realized,
        &b.bytes,
    )?;
    let layout = forged_layout(a.identity, &realized)?;
    let before = observe(sandbox.path())?;
    let error = verify_in_store(sandbox.path(), a.identity, Depth::CompleteBlobIdentity)?
        .err()
        .ok_or("a contradicted blob was certified")?;
    let VerificationError::Refused {
        refusal,
        source: Some(source),
    } = error
    else {
        return Err(format!("contradiction lost its class or cause: {error:?}").into());
    };
    assert_eq!(
        refusal,
        Refusal::Corrupt {
            subject: Subject::Blob {
                identity: a.identity
            },
            expected: Observation::Blob(a.identity),
            observed: Observation::Blob(observed),
        }
    );
    assert!(
        matches!(source.as_ref(), VerificationSource::Closure(Closure::BlobIdentityMismatch { layout: named, expected, observed: actual })
            if *named == layout && *expected == a.identity && *actual == observed),
        "the typed cause must name the layout and both identities: {source:?}"
    );
    assert_eq!(
        observe(sandbox.path())?,
        before,
        "refusal must not touch the store"
    );
    Ok(())
}

#[test]
fn a_contradicted_blob_leaves_its_intact_neighbour_verifiable() -> TestResult<()> {
    let [a, b] = [state("state-a")?, state("state-b")?];
    let mut realized = a.bytes.clone();
    *realized.first_mut().ok_or("state A is empty")? ^= 1;
    let sandbox = build_contradicting(
        "verify-worldline-neighbour",
        a.identity,
        &realized,
        &b.bytes,
    )?;
    let report = verify_in_store(sandbox.path(), b.identity, Depth::CompleteBlobIdentity)??;
    let claims: Vec<_> = report
        .subjects()
        .iter()
        .map(|claim| (claim.subject(), claim.depth()))
        .collect();
    assert_eq!(
        claims,
        [(
            Subject::Blob {
                identity: b.identity
            },
            Depth::CompleteBlobIdentity
        )],
        "state B must verify completely beside the contradicted state A"
    );
    Ok(())
}

/// The frozen v1 `BlobId` preimage, assembled without Keep's identity code.
fn independent_identity(bytes: &[u8]) -> TestResult<BlobId> {
    let length = u64::try_from(bytes.len())?;
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"KEEP:BLOB:DATA\0\0");
    hasher.update(&1_u16.to_be_bytes());
    hasher.update(&[1]);
    hasher.update(bytes);
    hasher.update(&length.to_be_bytes());
    let digest = hasher.finalize().to_hex();
    Ok(format!("keep:blob:v1:blake3-256:{length}:{digest}").parse()?)
}

fn forged_layout(claimed: BlobId, realized: &[u8]) -> TestResult<keep::LayoutId> {
    let spans = identify(realized)?.spans;
    Ok(keep::AdmittedLayout::from_spans(
        claimed,
        keep::RegisteredStorageProfile::FAST_CDC_64K_V1,
        spans,
        keep::LayoutEntryLimit::MAXIMUM,
    )?
    .encode_record()?
    .id())
}
