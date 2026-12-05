//! An exact durable layout request uses that layout or refuses.
//!
//! Size: medium. Oracle: the conformance corpus's `profile-boundary-mismatch`
//! record, an independently encoded second layout of 262,145 zero bytes whose
//! every chunk the store holds but whose layout record it does not.
//!
//! Automatic selection over two layouts of one blob is not exercised here: the
//! durable store selects among retained anchors only, snapshot admission
//! verifies every retained closure against the registered profile, and that
//! profile admits exactly one layout per blob, so no admitted durable state
//! retains two. The reference store's in-crate laws cover that half.
//!
//! Delete when exact durable layout reads are removed.

use std::error::Error;

use super::durable_fixture::{build, policy};
use crate::layout_mutation_support::mutation_cases;
use keep::{
    AdmittedLayout, BlobId, DurableReadError, DurableStore, LayoutDecodePolicy, LayoutEntryLimit,
    ReaderAttemptLimit,
};

#[test]
fn an_exact_durable_request_for_an_absent_layout_of_a_present_blob_is_refused()
-> Result<(), Box<dyn Error>> {
    let blob = vec![0_u8; 262_145];
    let alternative_head = vec![0_u8; 262_143];
    let alternative_tail = [0_u8; 2];
    let encoded = mutation_cases()?
        .into_iter()
        .find(|candidate| candidate.case() == "profile-boundary-mismatch")
        .ok_or("profile-boundary mismatch fixture is absent")?
        .mutated_record()?;
    let alternative = AdmittedLayout::decode_record(
        &encoded,
        LayoutDecodePolicy::new(LayoutEntryLimit::MAXIMUM),
    )?;
    let target = BlobId::hash_bytes(&blob)?;
    assert_eq!(
        alternative.target(),
        target,
        "fixture must name the present blob"
    );
    let absent = alternative.encode_record()?.id();
    let sandbox = build(
        "durable-exact-absent-layout",
        &[&blob, &alternative_head, &alternative_tail],
    )?;
    let snapshot = DurableStore::open(
        sandbox.path(),
        policy()?,
        ReaderAttemptLimit::DEFAULT,
        keep::StoreExpectation::NoExpectation,
    )?
    .snapshot()?;
    assert!(snapshot.contains_blob(target)?);
    let mut output = vec![0xAB];

    let refusal = snapshot
        .reconstruct_layout(absent, &mut output)
        .err()
        .ok_or("an absent layout was served from the blob's retained layout")?;

    assert!(
        matches!(refusal, DurableReadError::LayoutMissing { requested } if requested == absent),
        "absent layout must refuse as LayoutMissing naming it: {refusal:?}"
    );
    assert_eq!(output, [0xAB]);
    Ok(())
}
