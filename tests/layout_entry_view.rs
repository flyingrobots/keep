//! Generated laws for the storage-agnostic layout entry view (ADR-0015).
//!
//! Every observation the view offers (length, indexed access with its
//! bounds, forward, reverse and interleaved iteration with exact remaining
//! lengths, `nth` from both ends, and offset partitioning) must equal the same
//! observation of an oracle slice of the expected entries.
//!
//! Oracles: for CDC layouts, the detector spans the layout was admitted from
//! (class 3, the admission relation). For synthetic layouts of 1,023 to 3,073
//! entries, which cross 1,024-entry block boundaries, each entry's specified
//! offset and length per index (class 1) pins `get`, the canonical record
//! re-encoded through the view must equal the decoded record byte for byte
//! (which pins every digest), and the remaining observations must agree with
//! that pinned sequence. Until #448 the oracle was the contiguous slice from
//! `AdmittedLayout::entries`, which no longer exists.

pub(crate) mod support;

use std::error::Error;
use std::io;

use keep::{AdmittedLayout, BlobId, LayoutEntry, LayoutEntryLimit, RegisteredStorageProfile};
use support::detect_spans;
use support::synthetic_layout_record::{
    is_synthetic_entry, synthetic_layout, synthetic_layout_record,
};

/// Blob lengths spanning zero, one, a few, and dozens of entries.
const LENGTHS: [usize; 7] = [0, 1, 16_383, 65_537, 262_145, 1_000_003, 3_000_017];
/// Synthetic entry counts on both sides of one, two and three block bounds.
const BLOCK_EDGE_COUNTS: [u32; 7] = [1_023, 1_024, 1_025, 2_047, 2_048, 2_049, 3_073];

#[test]
fn entry_view_agrees_with_the_admitted_spans() -> Result<(), Box<dyn Error>> {
    let mut observed_counts = Vec::new();
    for (case, length) in LENGTHS.into_iter().enumerate() {
        let source = generated_bytes(length, case)?;
        let spans = detect_spans(&source)?;
        let expected: Vec<LayoutEntry> = spans.iter().copied().map(LayoutEntry::from).collect();
        let layout = generated_layout(&source)?;
        assert_view_agrees(&layout, &expected)?;
        observed_counts.push(layout.entry_view().len());
    }
    let constant = vec![0_u8; 786_432];
    let expected: Vec<LayoutEntry> = detect_spans(&constant)?
        .into_iter()
        .map(LayoutEntry::from)
        .collect();
    assert_view_agrees(&generated_layout(&constant)?, &expected)?;

    // The generator must reach the empty, single and many-entry shapes, or
    // the agreement above says nothing about them.
    assert!(observed_counts.contains(&0));
    assert!(observed_counts.contains(&1));
    assert!(observed_counts.iter().any(|count| *count > 16));
    Ok(())
}

#[test]
fn entry_view_agrees_across_entry_block_boundaries() -> Result<(), Box<dyn Error>> {
    for count in BLOCK_EDGE_COUNTS {
        let record = synthetic_layout_record(count)?;
        let layout = synthetic_layout(count)?;
        let view = layout.entry_view();
        assert_eq!(view.len(), usize::try_from(count)?);
        let pinned: Vec<LayoutEntry> = (0..view.len())
            .filter_map(|index| view.get(index))
            .collect();
        assert_eq!(pinned.len(), view.len(), "get skipped an entry at {count}");
        for (index, entry) in pinned.iter().enumerate() {
            assert!(
                is_synthetic_entry(*entry, index),
                "entry {index} of {count}"
            );
        }
        assert_eq!(
            layout.encode_record()?.bytes(),
            record.as_slice(),
            "{count}"
        );
        assert_view_agrees(&layout, &pinned)?;
    }
    Ok(())
}

fn assert_view_agrees(
    layout: &AdmittedLayout,
    slice: &[LayoutEntry],
) -> Result<(), Box<dyn Error>> {
    assert_indexing_agrees(layout, slice);
    assert_iteration_agrees(layout, slice);
    assert_interleaved_exact_size(layout, slice)?;
    assert_nth_agrees(layout, slice)?;
    assert_partition_agrees(layout, slice);
    Ok(())
}

fn assert_indexing_agrees(layout: &AdmittedLayout, slice: &[LayoutEntry]) {
    let view = layout.entry_view();
    assert_eq!(view.len(), slice.len());
    assert_eq!(view.is_empty(), slice.is_empty());
    for index in 0..slice.len() {
        assert_eq!(view.get(index), slice.get(index).copied());
    }
    for past_end in [slice.len(), slice.len().saturating_add(1), usize::MAX] {
        assert_eq!(view.get(past_end), None);
    }
}

fn assert_iteration_agrees(layout: &AdmittedLayout, slice: &[LayoutEntry]) {
    let view = layout.entry_view();
    assert!(view.iter().eq(slice.iter().copied()));
    assert!(view.iter().rev().eq(slice.iter().rev().copied()));
    assert!(view.into_iter().eq(slice.iter().copied()));
    assert_eq!(view.iter().len(), slice.len());
    assert_eq!(view.iter().next_back(), slice.last().copied());
    assert_eq!(view.iter().count(), slice.len());
}

fn assert_interleaved_exact_size(
    layout: &AdmittedLayout,
    slice: &[LayoutEntry],
) -> Result<(), Box<dyn Error>> {
    let mut iter = layout.entry_view().iter();
    let mut front = 0_usize;
    let mut back = slice.len();
    let mut take_front = true;
    while front < back {
        let remaining = back
            .checked_sub(front)
            .ok_or_else(|| io::Error::other("cursor inverted"))?;
        assert_eq!(iter.len(), remaining);
        assert_eq!(iter.size_hint(), (remaining, Some(remaining)));
        if take_front {
            assert_eq!(iter.next(), slice.get(front).copied());
            front = front.checked_add(1).ok_or("front cursor overflow")?;
        } else {
            back = back.checked_sub(1).ok_or("back cursor underflow")?;
            assert_eq!(iter.next_back(), slice.get(back).copied());
        }
        take_front = !take_front;
    }
    assert_eq!(iter.len(), 0);
    assert_eq!(iter.next(), None);
    assert_eq!(iter.next_back(), None);
    assert_eq!(iter.next(), None);
    Ok(())
}

fn assert_nth_agrees(layout: &AdmittedLayout, slice: &[LayoutEntry]) -> Result<(), Box<dyn Error>> {
    let view = layout.entry_view();
    let beyond = slice.len().checked_add(2).ok_or("skip bound overflow")?;
    for skip in (0..beyond).chain([usize::MAX]) {
        assert_eq!(view.iter().nth(skip), slice.get(skip).copied());
        assert_eq!(
            view.iter().nth_back(skip),
            slice.iter().nth_back(skip).copied()
        );
        let mut skipped = view.iter();
        let mut expected = slice.iter().copied();
        assert_eq!(skipped.nth(skip), expected.nth(skip));
        assert_eq!(skipped.len(), expected.len());
        assert!(skipped.eq(expected));
    }
    Ok(())
}

fn assert_partition_agrees(layout: &AdmittedLayout, slice: &[LayoutEntry]) {
    let view = layout.entry_view();
    let mut thresholds = vec![0_u64, 1, u64::MAX, layout.target().logical_length().get()];
    for entry in slice {
        let offset = entry.offset().get();
        thresholds.extend([offset.saturating_sub(1), offset, offset.saturating_add(1)]);
    }
    for threshold in thresholds {
        assert_eq!(
            view.partition_point_by_offset(|offset| offset.get() < threshold),
            slice.partition_point(|entry| entry.offset().get() < threshold)
        );
        assert_eq!(
            view.partition_point_by_offset(|offset| offset.get() <= threshold),
            slice.partition_point(|entry| entry.offset().get() <= threshold)
        );
    }
}

fn generated_layout(source: &[u8]) -> Result<AdmittedLayout, Box<dyn Error>> {
    Ok(AdmittedLayout::from_spans(
        BlobId::hash_bytes(source)?,
        RegisteredStorageProfile::FAST_CDC_64K_V1,
        detect_spans(source)?,
        LayoutEntryLimit::MAXIMUM,
    )?)
}

fn generated_bytes(length: usize, case: usize) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut state = 0xd1b5_4a32_d192_ed03_u64
        .checked_add(u64::try_from(case)?)
        .ok_or("generated seed overflow")?;
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(length)?;
    for _ in 0..length {
        state ^= state.wrapping_shl(13);
        state ^= state.wrapping_shr(7);
        state ^= state.wrapping_shl(17);
        bytes.push(u8::try_from(state & u64::from(u8::MAX))?);
    }
    Ok(bytes)
}
