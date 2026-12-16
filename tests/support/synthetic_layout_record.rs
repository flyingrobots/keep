//! Canonical version-1 layout records of any admissible entry count.
//!
//! A CDC stream needs at least 16 KiB per chunk, so layouts of thousands to a
//! million entries are built here instead: every entry is 16,384 bytes at its
//! contiguous offset, with a digest derived from its index. The header is a
//! production-encoded record's header with only the record length, entry
//! count and target replaced, and the checksum is recomputed independently
//! (layout record format v1: `KEEP:LAYOUT:SUM\0`, version, algorithm,
//! covered bytes, covered length).

use std::error::Error;

use keep::{
    AdmittedLayout, BlobId, FastCdc, LayoutDecodePolicy, LayoutEntry, LayoutEntryLimit,
    RegisteredStorageProfile,
};

const HEADER_LENGTH: usize = 144;
const ENTRY_LENGTH: usize = 44;
const CHECKSUM_LENGTH: usize = 32;
const RECORD_LENGTH_OFFSET: usize = 28;
const ENTRY_COUNT_OFFSET: usize = 36;
const TARGET_OFFSET: usize = 44;
const TARGET_LENGTH: usize = 59;
/// Length of every synthetic entry: the profile minimum, lawful anywhere.
pub(crate) const SYNTHETIC_ENTRY_LENGTH: u32 = 16_384;

/// The canonical record of `count` synthetic entries.
///
/// # Errors
///
/// Returns an error when the count or record length overflows, or when the
/// production template cannot be built.
pub(crate) fn synthetic_layout_record(count: u32) -> Result<Vec<u8>, Box<dyn Error>> {
    let entries = usize::try_from(count)?;
    let record_length = entries
        .checked_mul(ENTRY_LENGTH)
        .and_then(|bytes| bytes.checked_add(HEADER_LENGTH + CHECKSUM_LENGTH))
        .ok_or("record length overflow")?;
    let mut record = Vec::new();
    record.try_reserve_exact(record_length)?;
    record.extend_from_slice(&template_header()?);
    patch(
        &mut record,
        RECORD_LENGTH_OFFSET,
        &u64::try_from(record_length)?.to_be_bytes(),
    )?;
    patch(&mut record, ENTRY_COUNT_OFFSET, &count.to_be_bytes())?;
    let target = synthetic_target(count)?.encode_binary();
    if target.len() != TARGET_LENGTH {
        return Err("target encoding width changed".into());
    }
    patch(&mut record, TARGET_OFFSET, &target)?;
    for index in 0..count {
        let offset = u64::from(index)
            .checked_mul(u64::from(SYNTHETIC_ENTRY_LENGTH))
            .ok_or("entry offset overflow")?;
        record.extend_from_slice(&offset.to_be_bytes());
        record.extend_from_slice(&SYNTHETIC_ENTRY_LENGTH.to_be_bytes());
        record.extend_from_slice(&entry_digest(index));
    }
    let checksum = checksum(&record)?;
    record.extend_from_slice(&checksum);
    Ok(record)
}

/// Decodes the synthetic record of `count` entries.
///
/// # Errors
///
/// Returns the record construction or decoding error.
pub(crate) fn synthetic_layout(count: u32) -> Result<AdmittedLayout, Box<dyn Error>> {
    let record = synthetic_layout_record(count)?;
    let policy = LayoutDecodePolicy::new(LayoutEntryLimit::MAXIMUM);
    Ok(AdmittedLayout::decode_record(&record, policy)?)
}

/// The blob identity the synthetic record of `count` entries names.
///
/// # Errors
///
/// Returns an error when the identity text does not parse.
pub(crate) fn synthetic_target(count: u32) -> Result<BlobId, Box<dyn Error>> {
    let length = u64::from(count)
        .checked_mul(u64::from(SYNTHETIC_ENTRY_LENGTH))
        .ok_or("target length overflow")?;
    let text = format!("keep:blob:v1:blake3-256:{length}:{}", "5a".repeat(32));
    Ok(text.parse::<BlobId>()?)
}

/// The digest bytes of synthetic entry `index`.
#[must_use]
pub(crate) fn entry_digest(index: u32) -> [u8; 32] {
    let mut digest = [0xa5_u8; 32];
    for (slot, byte) in digest.iter_mut().zip(index.to_be_bytes()) {
        *slot = byte;
    }
    digest
}

/// Whether `entry` has synthetic entry `index`'s coordinates, judged from the
/// record's specified offsets and lengths rather than from the decoder.
/// Offsets are distinct, so this pins position; digests are checked by
/// re-encoding the whole layout.
#[must_use]
pub(crate) fn is_synthetic_entry(entry: LayoutEntry, index: usize) -> bool {
    let offset = u64::try_from(index)
        .ok()
        .and_then(|index| index.checked_mul(u64::from(SYNTHETIC_ENTRY_LENGTH)));
    Some(entry.offset().get()) == offset
        && entry.chunk_id().length().get() == SYNTHETIC_ENTRY_LENGTH
}

fn template_header() -> Result<Vec<u8>, Box<dyn Error>> {
    let source = [7_u8];
    let mut spans = Vec::new();
    let mut detector = FastCdc::new();
    detector.feed(&source, |span| spans.push(span))?;
    spans.extend(detector.finish()?);
    let layout = AdmittedLayout::from_spans(
        BlobId::hash_bytes(&source)?,
        RegisteredStorageProfile::FAST_CDC_64K_V1,
        spans,
        LayoutEntryLimit::MAXIMUM,
    )?;
    let record = layout.encode_record()?;
    Ok(record
        .bytes()
        .get(..HEADER_LENGTH)
        .ok_or("template record is shorter than its header")?
        .to_vec())
}

fn checksum(covered: &[u8]) -> Result<[u8; 32], Box<dyn Error>> {
    let mut state = blake3::Hasher::new();
    state.update(b"KEEP:LAYOUT:SUM\0");
    state.update(&1_u16.to_be_bytes());
    state.update(&[1_u8]);
    state.update(covered);
    state.update(&u64::try_from(covered.len())?.to_be_bytes());
    Ok(*state.finalize().as_bytes())
}

fn patch(record: &mut [u8], offset: usize, value: &[u8]) -> Result<(), Box<dyn Error>> {
    let end = offset.checked_add(value.len()).ok_or("patch overflow")?;
    record
        .get_mut(offset..end)
        .ok_or("patch out of range")?
        .copy_from_slice(value);
    Ok(())
}
