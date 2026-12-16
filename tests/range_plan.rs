//! Public exact byte-range coordinate and planning laws.

pub(crate) mod support;

use std::error::Error;
use std::io;

use keep::{
    AdmittedLayout, BlobId, ByteLength, ByteOffset, ByteRange, ByteRangeError, FastCdc,
    LayoutEntryLimit, RangePlanError, RegisteredStorageProfile,
};
use support::detect_spans;

#[test]
fn range_construction_refuses_only_end_overflow() {
    let range = ByteRange::new(ByteOffset::new(7), ByteLength::new(5));
    assert!(matches!(
        range,
        Ok(admitted)
            if admitted.offset() == ByteOffset::new(7)
                && admitted.length() == ByteLength::new(5)
                && admitted.end() == ByteOffset::new(12)
                && !admitted.is_empty()
    ));

    let empty = ByteRange::new(ByteOffset::new(u64::MAX), ByteLength::ZERO);
    assert!(matches!(empty, Ok(admitted) if admitted.is_empty()));

    let overflow = ByteRange::new(ByteOffset::new(u64::MAX), ByteLength::new(1));
    assert!(matches!(
        overflow,
        Err(ByteRangeError::EndOverflow { offset, length })
            if offset == ByteOffset::new(u64::MAX) && length == ByteLength::new(1)
    ));
}

#[test]
fn empty_ranges_select_no_chunks_at_every_lawful_coordinate() -> Result<(), Box<dyn Error>> {
    let layout = multi_chunk_layout()?;
    let blob_length = layout.target().logical_length().get();
    let final_byte = blob_length
        .checked_sub(1)
        .ok_or_else(|| io::Error::other("fixture blob is empty"))?;
    for offset in [0, 1, final_byte, blob_length] {
        let requested = ByteRange::new(ByteOffset::new(offset), ByteLength::ZERO)?;
        let plan = layout.plan_range(requested)?;

        assert_eq!(plan.requested(), requested);
        assert_eq!(plan.first_entry(), None);
        assert_eq!(plan.entry_count(), 0);
    }
    Ok(())
}

#[test]
fn planning_selects_the_minimal_ordered_overlap() -> Result<(), Box<dyn Error>> {
    let layout = multi_chunk_layout()?;
    let entries = layout.entry_view();
    let first_end = u64::from(
        entries
            .get(0)
            .ok_or_else(|| io::Error::other("fixture layout is empty"))?
            .chunk_id()
            .length()
            .get(),
    );
    let total = layout.target().logical_length().get();
    let last_index = entries
        .len()
        .checked_sub(1)
        .ok_or_else(|| io::Error::other("fixture layout is empty"))?;

    let first = layout.plan_range(ByteRange::new(ByteOffset::ZERO, ByteLength::new(1))?)?;
    assert_eq!(first.first_entry(), Some(0));
    assert_eq!(first.entry_count(), 1);

    let cross = layout.plan_range(ByteRange::new(
        ByteOffset::new(
            first_end
                .checked_sub(1)
                .ok_or_else(|| io::Error::other("first chunk is empty"))?,
        ),
        ByteLength::new(2),
    )?)?;
    assert_eq!(cross.first_entry(), Some(0));
    assert_eq!(cross.entry_count(), 2);

    let last = layout.plan_range(ByteRange::new(
        ByteOffset::new(
            total
                .checked_sub(1)
                .ok_or_else(|| io::Error::other("fixture blob is empty"))?,
        ),
        ByteLength::new(1),
    )?)?;
    assert_eq!(last.first_entry(), Some(last_index));
    assert_eq!(last.entry_count(), 1);

    let full = layout.plan_range(ByteRange::new(ByteOffset::ZERO, ByteLength::new(total))?)?;
    assert_eq!(full.first_entry(), Some(0));
    assert_eq!(full.entry_count(), entries.len());
    Ok(())
}

#[test]
fn planning_refuses_every_coordinate_past_the_target() -> Result<(), Box<dyn Error>> {
    let layout = multi_chunk_layout()?;
    let blob_length = layout.target().logical_length();
    let past_end = blob_length
        .get()
        .checked_add(1)
        .ok_or_else(|| io::Error::other("fixture length cannot advance"))?;
    let starts_past_end = ByteRange::new(ByteOffset::new(past_end), ByteLength::ZERO)?;
    let ends_past_end = ByteRange::new(ByteOffset::new(blob_length.get()), ByteLength::new(1))?;

    assert!(matches!(
        layout.plan_range(starts_past_end),
        Err(RangePlanError::OutOfBounds {
            requested,
            target_length
        }) if requested == starts_past_end && target_length == blob_length
    ));
    assert!(matches!(
        layout.plan_range(ends_past_end),
        Err(RangePlanError::OutOfBounds {
            requested,
            target_length
        }) if requested == ends_past_end && target_length == blob_length
    ));
    Ok(())
}

#[test]
fn planning_agrees_with_a_linear_overlap_scan_at_every_boundary() -> Result<(), Box<dyn Error>> {
    for layout in [multi_chunk_layout()?, varied_chunk_layout()?] {
        let coordinates = boundary_coordinates(&layout);
        for &start in &coordinates {
            for &end in coordinates.iter().filter(|end| **end >= start) {
                let length = end.checked_sub(start).ok_or("range inverted")?;
                let requested = ByteRange::new(ByteOffset::new(start), ByteLength::new(length))?;
                let plan = layout.plan_range(requested)?;
                let (first, count) = linear_overlap(&layout, start, end)?;
                assert_eq!((plan.first_entry(), plan.entry_count()), (first, count));
            }
        }
    }
    Ok(())
}

/// Every entry boundary, one byte either side of it, and both blob ends.
fn boundary_coordinates(layout: &AdmittedLayout) -> Vec<u64> {
    let total = layout.target().logical_length().get();
    let mut coordinates = vec![0, total, total.saturating_sub(1)];
    for entry in layout.entry_view() {
        let offset = entry.offset().get();
        coordinates.extend([offset.saturating_sub(1), offset, offset.saturating_add(1)]);
    }
    coordinates.retain(|coordinate| *coordinate <= total);
    coordinates.sort_unstable();
    coordinates.dedup();
    coordinates
}

/// The first selected entry, if any, and how many entries are selected.
type Selection = (Option<usize>, usize);

/// The oracle: scan every entry and keep those whose bytes meet the range.
fn linear_overlap(
    layout: &AdmittedLayout,
    start: u64,
    end: u64,
) -> Result<Selection, Box<dyn Error>> {
    let mut selected = Vec::new();
    for (index, entry) in layout.entry_view().iter().enumerate() {
        let entry_start = entry.offset().get();
        let entry_end = entry_start
            .checked_add(u64::from(entry.chunk_id().length().get()))
            .ok_or("entry end overflow")?;
        if start < end && entry_start < end && entry_end > start {
            selected.push(index);
        }
    }
    Ok((selected.first().copied(), selected.len()))
}

fn varied_chunk_layout() -> Result<AdmittedLayout, Box<dyn Error>> {
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    let mut source = Vec::new();
    source.try_reserve_exact(700_001)?;
    for _ in 0..700_001 {
        state ^= state.wrapping_shl(13);
        state ^= state.wrapping_shr(7);
        state ^= state.wrapping_shl(17);
        source.push(u8::try_from(state & u64::from(u8::MAX))?);
    }
    let target = BlobId::hash_bytes(&source)?;
    let layout = AdmittedLayout::from_spans(
        target,
        RegisteredStorageProfile::FAST_CDC_64K_V1,
        detect_spans(&source)?,
        LayoutEntryLimit::MAXIMUM,
    )?;
    if layout.entry_view().len() < 4 {
        return Err(io::Error::other("varied fixture must span several entries").into());
    }
    Ok(layout)
}

fn multi_chunk_layout() -> Result<AdmittedLayout, Box<dyn Error>> {
    let maximum = usize::try_from(FastCdc::MAXIMUM_CHUNK_LENGTH.get())?;
    let source_length = maximum
        .checked_mul(3)
        .ok_or_else(|| io::Error::other("fixture length overflow"))?;
    let source = vec![0_u8; source_length];
    let target = BlobId::hash_bytes(&source)?;
    Ok(AdmittedLayout::from_spans(
        target,
        RegisteredStorageProfile::FAST_CDC_64K_V1,
        detect_spans(&source)?,
        LayoutEntryLimit::MAXIMUM,
    )?)
}
