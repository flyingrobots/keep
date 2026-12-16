//! Generated laws for the storage-agnostic layout entry view (ADR-0015).
//!
//! Change kind: additive public API. Oracle: the contiguous entry slice that
//! `AdmittedLayout::entries` still returns. Every observation the view offers
//! (length, indexed access with its bounds, forward, reverse and interleaved
//! iteration with exact remaining lengths, `nth` from both ends, and
//! offset partitioning) must equal the same observation of the slice.

pub(crate) mod support;

use std::error::Error;
use std::io;

use keep::{AdmittedLayout, BlobId, LayoutEntry, LayoutEntryLimit, RegisteredStorageProfile};
use support::detect_spans;

/// Blob lengths spanning zero, one, a few, and dozens of entries.
const LENGTHS: [usize; 7] = [0, 1, 16_383, 65_537, 262_145, 1_000_003, 3_000_017];

#[test]
fn entry_view_agrees_with_the_entry_slice() -> Result<(), Box<dyn Error>> {
    let mut observed_counts = Vec::new();
    for (case, length) in LENGTHS.into_iter().enumerate() {
        let layout = generated_layout(&generated_bytes(length, case)?)?;
        assert_view_agrees(&layout)?;
        observed_counts.push(layout.entry_view().len());
    }
    let constant = generated_layout(&vec![0_u8; 786_432])?;
    assert_view_agrees(&constant)?;

    // The generator must reach the empty, single and many-entry shapes, or
    // the agreement above says nothing about them.
    assert!(observed_counts.contains(&0));
    assert!(observed_counts.contains(&1));
    assert!(observed_counts.iter().any(|count| *count > 16));
    Ok(())
}

#[expect(
    deprecated,
    reason = "the contiguous slice is the oracle the view must agree with"
)]
fn assert_view_agrees(layout: &AdmittedLayout) -> Result<(), Box<dyn Error>> {
    let slice = layout.entries();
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
