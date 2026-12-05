//! Specified chunk payloads packed into in-memory segments and catalogs.
//!
//! Every size here is derived from the frozen store format pages, never from
//! decoding the bytes this module produces: a segment is a 64-byte header,
//! complete records, and a 128-byte seal (`docs/formats/store/segment.md`); a
//! complete record is its payload plus 144 framing bytes, and a catalog is a
//! 128-byte header, 160-byte entries, and a 64-byte trailer
//! (`docs/formats/store/catalog.md`).

use std::cell::RefCell;
use std::error::Error;
use std::io::{self, Write};
use std::rc::Rc;

use super::format_oracle;
use crate::{AdmittedSegmentRecord, SegmentRecordLimit, SegmentStage, StagedSegment};

type ResultOf<T> = Result<T, Box<dyn Error>>;

const SEGMENT_HEADER_LENGTH: u64 = 64;
const SEGMENT_SEAL_LENGTH: u64 = 128;
const RECORD_FRAMING_LENGTH: u64 = 144;
const CATALOG_HEADER_LENGTH: usize = 128;
const CATALOG_ENTRY_LENGTH: usize = 160;
const CATALOG_TRAILER_LENGTH: usize = 64;
const CATALOG_ENTRY_COUNT_FIELD: usize = 64;
const CATALOG_LENGTH_FIELD: usize = 72;
const ENTRY_RECORD_OFFSET_FIELD: usize = 96;

/// Returns `count` chunk payloads that differ in both content and length.
pub(super) fn payloads(count: u8) -> Vec<Vec<u8>> {
    (0..count)
        .map(|index| vec![index; usize::from(index).saturating_mul(5).saturating_add(1)])
        .collect()
}

/// Returns the complete record bytes one scan of these payloads must decode.
pub(super) fn record_bytes(payloads: &[Vec<u8>]) -> ResultOf<u64> {
    let mut total = 0_u64;
    for payload in payloads {
        total = total
            .checked_add(record_length(payload)?)
            .ok_or("specified record bytes overflow")?;
    }
    Ok(total)
}

/// Returns the absolute segment offset of each payload's record, in order.
pub(super) fn record_offsets(payloads: &[Vec<u8>]) -> ResultOf<Vec<u64>> {
    let mut offsets = Vec::new();
    let mut offset = SEGMENT_HEADER_LENGTH;
    for payload in payloads {
        offsets.push(offset);
        offset = offset
            .checked_add(record_length(payload)?)
            .ok_or("specified record offset overflow")?;
    }
    Ok(offsets)
}

/// Seals the payloads, in order, as the chunk records of one segment.
///
/// Refuses its own output unless the encoded length equals the specified
/// header, record, and seal sizes, so later laws scan known segment bytes.
pub(super) fn segment(payloads: &[Vec<u8>]) -> ResultOf<Vec<u8>> {
    let output = Rc::new(RefCell::new(Vec::new()));
    let mut staged =
        StagedSegment::begin(MemoryStage(Rc::clone(&output)), SegmentRecordLimit::MAXIMUM)?;
    for payload in payloads {
        staged = staged.append(AdmittedSegmentRecord::for_chunk(payload)?)?;
    }
    let _sealed = staged.seal()?;
    let encoded = output.borrow().clone();
    let specified = SEGMENT_HEADER_LENGTH
        .checked_add(record_bytes(payloads)?)
        .and_then(|length| length.checked_add(SEGMENT_SEAL_LENGTH))
        .ok_or("specified segment length overflow")?;
    if u64::try_from(encoded.len())? != specified {
        return Err(format!(
            "segment fixture is {} bytes; the format specifies {specified}",
            encoded.len()
        )
        .into());
    }
    Ok(encoded)
}

/// Rewrites a one-segment catalog to keep only entries at `record_offsets`.
///
/// Entry order is preserved, so the result stays canonically sorted. The
/// header count and length are restated and the trailer is resealed by the
/// independent catalog format oracle.
pub(super) fn catalog_selecting(catalog: &[u8], record_offsets: &[u64]) -> ResultOf<Vec<u8>> {
    let entries_end = catalog
        .len()
        .checked_sub(CATALOG_TRAILER_LENGTH)
        .ok_or("catalog fixture lacks its trailer")?;
    let mut selected = catalog
        .get(..CATALOG_HEADER_LENGTH)
        .ok_or("catalog fixture lacks its header")?
        .to_vec();
    let entries = catalog
        .get(CATALOG_HEADER_LENGTH..entries_end)
        .ok_or("catalog fixture lacks its entries")?;
    let mut kept = 0_u64;
    for entry in entries.chunks_exact(CATALOG_ENTRY_LENGTH) {
        if record_offsets.contains(&read_u64(entry, ENTRY_RECORD_OFFSET_FIELD)?) {
            selected.extend_from_slice(entry);
            kept = kept.checked_add(1).ok_or("kept entry count overflow")?;
        }
    }
    selected.extend_from_slice(&[0; CATALOG_TRAILER_LENGTH]);
    let length = u64::try_from(selected.len())?;
    write_u64(&mut selected, CATALOG_ENTRY_COUNT_FIELD, kept)?;
    write_u64(&mut selected, CATALOG_LENGTH_FIELD, length)?;
    format_oracle::seal(&mut selected)?;
    Ok(selected)
}

fn record_length(payload: &[u8]) -> ResultOf<u64> {
    u64::try_from(payload.len())?
        .checked_add(RECORD_FRAMING_LENGTH)
        .ok_or_else(|| "specified record length overflow".into())
}

fn read_u64(bytes: &[u8], offset: usize) -> ResultOf<u64> {
    let end = offset.checked_add(8).ok_or("field offset overflow")?;
    let field = bytes.get(offset..end).ok_or("fixture lacks a u64 field")?;
    Ok(u64::from_be_bytes(field.try_into()?))
}

fn write_u64(bytes: &mut [u8], offset: usize, value: u64) -> ResultOf<()> {
    let end = offset.checked_add(8).ok_or("field offset overflow")?;
    bytes
        .get_mut(offset..end)
        .ok_or("fixture lacks a u64 field")?
        .copy_from_slice(&value.to_be_bytes());
    Ok(())
}

struct MemoryStage(Rc<RefCell<Vec<u8>>>);

impl Write for MemoryStage {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl SegmentStage for MemoryStage {
    fn synchronize(&mut self) -> io::Result<()> {
        Ok(())
    }
}
