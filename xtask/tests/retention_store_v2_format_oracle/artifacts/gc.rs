// This included source owns construction of the GC retirement intent and
// receipt records over the accepted version-1 and version-2 fixtures.

const GC_CANDIDATE_SET_DOMAIN: &[u8] = b"keep.gc-candidate-set/v2\0";
const GC_INTENT_DOMAIN: &[u8] = b"keep.gc-retirement-intent/v2\0";
const GC_INTENT_CHECKSUM_DOMAIN: &[u8] = b"keep.gc-retirement-intent-checksum/v2\0";
const GC_RECEIPT_CHECKSUM_DOMAIN: &[u8] = b"keep.gc-retirement-receipt-checksum/v2\0";
// Fixture-only stand-in domains. Both were definition rows read by the
// migration records and left `definition.tsv` with migration (ADR-0010). The
// frozen GC fixtures still carry the digests they produced, so the oracle
// keeps the two preimages to reconstruct those exact bytes.
const EMPTY_DISPOSITION_SET_DOMAIN: &[u8] = b"keep.empty-disposition-set/v2\0";
const POOL_STAND_IN_DOMAIN: &[u8] = b"keep.store-v1-pool-inventory/v2\0";

struct GcSource {
    candidate_segment_digest: [u8; 32],
    candidate_segment_length: u64,
    candidate_evidence_digest: [u8; 32],
    catalog_digest: [u8; 32],
    catalog_proof_digest: [u8; 32],
    pool_state_digest: [u8; 32],
}

/// Reads every GC coordinate from accepted fixtures at fixed offsets: the
/// one-zero segment supplies the candidate (its digest, length, and record
/// checksum as fixture-only verification evidence); the generation-two
/// catalog and head supply the successor coordinates; the empty segment's
/// digest stands in for the post-retirement pool state.
fn gc_source() -> Result<GcSource, String> {
    let segment = decode_hex(V1_SEGMENT)?;
    let catalog_two = decode_hex(V1_CATALOG_TWO)?;
    let head_two = decode_hex(V1_HEAD_TWO)?;
    let empty_segment = decode_hex(V1_EMPTY_SEGMENT)?;
    require_length(&segment, 337, "version-1 source segment")?;
    require_length(&catalog_two, 352, "version-1 generation-two catalog")?;
    require_length(&head_two, 128, "version-1 generation-two head")?;
    require_length(&empty_segment, 192, "version-1 empty segment")?;
    Ok(GcSource {
        candidate_segment_digest: array_32(&segment, 273)?,
        candidate_segment_length: 337,
        candidate_evidence_digest: array_32(&segment, 177)?,
        catalog_digest: array_32(&catalog_two, 320)?,
        catalog_proof_digest: array_32(&head_two, 96)?,
        pool_state_digest: array_32(&empty_segment, 128)?,
    })
}

/// Digest standing in for the segment-pool identity: a two-entry counted set
/// naming the version-1 one-zero segment and its generation-one catalog.
///
/// Each 56-byte entry is a kind byte (`1` segment, `2` catalog), seven zero
/// bytes, a generation, the artifact length, and the artifact digest.
fn pool_stand_in_digest() -> Result<[u8; 32], String> {
    let segment = decode_hex(V1_SEGMENT)?;
    let catalog = decode_hex(V1_CATALOG)?;
    require_length(&segment, 337, "version-1 source segment")?;
    require_length(&catalog, 352, "version-1 source catalog")?;
    let mut preimage = 2_u32.to_be_bytes().to_vec();
    push_pool_entry(&mut preimage, 1, 0, 337, array_32(&segment, 273)?);
    push_pool_entry(&mut preimage, 2, 1, 352, array_32(&catalog, 320)?);
    require_length(&preimage, 116, "pool stand-in preimage")?;
    Ok(hash(POOL_STAND_IN_DOMAIN, &[&preimage]))
}

fn push_pool_entry(bytes: &mut Vec<u8>, kind: u8, generation: u64, length: u64, digest: [u8; 32]) {
    bytes.push(kind);
    bytes.extend_from_slice(&[0; 7]);
    push_u64(bytes, generation);
    push_u64(bytes, length);
    bytes.extend_from_slice(&digest);
}

fn array_32(bytes: &[u8], offset: usize) -> Result<[u8; 32], String> {
    let end = offset
        .checked_add(32)
        .ok_or_else(|| "digest offset overflow".to_owned())?;
    bytes
        .get(offset..end)
        .and_then(|field| <[u8; 32]>::try_from(field).ok())
        .ok_or_else(|| "digest field absent".to_owned())
}

fn build_gc_intent(
    profile_digest: [u8; 32],
    manifest: &ManifestArtifact,
) -> Result<Artifact, String> {
    let source = gc_source()?;
    let pool_digest = pool_stand_in_digest()?;
    let mut candidates = Vec::with_capacity(72);
    candidates.extend_from_slice(&source.candidate_segment_digest);
    push_u64(&mut candidates, source.candidate_segment_length);
    candidates.extend_from_slice(&source.candidate_evidence_digest);
    require_length(&candidates, 72, "GC candidate entry")?;
    let candidate_set_digest =
        hash(GC_CANDIDATE_SET_DOMAIN, &[&1_u32.to_be_bytes(), &candidates]);
    let empty_dispositions = hash(EMPTY_DISPOSITION_SET_DOMAIN, &[]);

    let mut bytes = Vec::with_capacity(320 + 72 + 64);
    bytes.extend_from_slice(b"KEEP:GC:INTENT2\0");
    push_u16(&mut bytes, 2);
    push_u16(&mut bytes, 320);
    push_u32(&mut bytes, 0);
    push_u64(&mut bytes, 320 + 72 + 64);
    push_u64(&mut bytes, 1);
    push_u16(&mut bytes, 72);
    push_u16(&mut bytes, 0);
    push_u32(&mut bytes, 1);
    push_u64(&mut bytes, 1);
    bytes.extend_from_slice(&manifest.digest);
    push_u64(&mut bytes, 2);
    bytes.extend_from_slice(&source.catalog_digest);
    push_u32(&mut bytes, 1);
    push_u32(&mut bytes, 1);
    bytes.extend_from_slice(&profile_digest);
    bytes.extend_from_slice(&source.catalog_proof_digest);
    bytes.extend_from_slice(&pool_digest);
    bytes.extend_from_slice(&empty_dispositions);
    push_u64(&mut bytes, 4);
    push_u64(&mut bytes, 5);
    push_u64(&mut bytes, 6);
    bytes.extend_from_slice(&candidate_set_digest);
    require_length(&bytes, 320, "GC intent header")?;
    bytes.extend_from_slice(&candidates);
    let intent_digest = hash(GC_INTENT_DOMAIN, &[&bytes]);
    bytes.extend_from_slice(&intent_digest);
    let checksum = hash(GC_INTENT_CHECKSUM_DOMAIN, &[&bytes]);
    bytes.extend_from_slice(&checksum);
    require_length(&bytes, 456, "GC intent")?;
    Ok(Artifact {
        case_name: "one-candidate-gc-intent",
        kind: "gc-intent",
        generation: "1",
        entry_count: "1",
        bound_digest: intent_digest,
        final_checksum: checksum,
        fixture: "one-candidate-gc-intent.hex",
        bytes,
    })
}

fn build_gc_receipt(intent: &Artifact) -> Result<Artifact, String> {
    let source = gc_source()?;
    let mut bytes = Vec::with_capacity(320);
    bytes.extend_from_slice(b"KEEP:GC:RECEIPT2");
    push_u16(&mut bytes, 2);
    push_u16(&mut bytes, 320);
    push_u32(&mut bytes, 0);
    push_u64(&mut bytes, u64_at(&intent.bytes, 32)?);
    bytes.extend_from_slice(&intent.bound_digest);
    bytes.extend_from_slice(&array_32(&intent.bytes, 288)?);
    bytes.extend_from_slice(&source.pool_state_digest);
    push_u64(&mut bytes, u64_at(&intent.bytes, 48)?);
    bytes.extend_from_slice(&array_32(&intent.bytes, 56)?);
    push_u64(&mut bytes, u64_at(&intent.bytes, 88)?);
    bytes.extend_from_slice(&array_32(&intent.bytes, 96)?);
    push_u64(&mut bytes, u64_at(&intent.bytes, 264)?);
    push_u64(&mut bytes, u64_at(&intent.bytes, 272)?);
    push_u64(&mut bytes, u64_at(&intent.bytes, 280)?);
    push_u64(&mut bytes, 1);
    bytes.extend_from_slice(&[0; 48]);
    require_length(&bytes, 288, "GC receipt checksum preimage")?;
    let checksum = hash(GC_RECEIPT_CHECKSUM_DOMAIN, &[&bytes]);
    bytes.extend_from_slice(&checksum);
    require_length(&bytes, 320, "GC receipt")?;
    Ok(Artifact {
        case_name: "one-candidate-gc-receipt",
        kind: "gc-receipt",
        generation: "1",
        entry_count: "1",
        bound_digest: intent.bound_digest,
        final_checksum: checksum,
        fixture: "one-candidate-gc-receipt.hex",
        bytes,
    })
}
