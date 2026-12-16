//! Laws that every entry-block reservation is fallible and typed.
//!
//! Subject: product behavior of the block builder and of
//! `AdmittedLayout::from_entries`, under a refused reservation injected by
//! the unit-test-only `reservation_fault` seam (the refusal is a genuine
//! capacity-overflow `TryReserveError`). Oracle: specified requirement
//! (class 1) of #448 and the Keep standard that allocation failure is a
//! typed refusal, never an abort: the exact error must come back, and no
//! entry may be lost or invented. A reservation that bypassed the seam (an
//! infallible `push` growing the index, or `into_boxed_slice` shrinking it)
//! would succeed where these laws require the refusal.

use std::collections::TryReserveError;

use super::super::reservation_fault::refuse_reservation;
use super::{LENGTH, entry};
use crate::layout::LayoutValidationError;
use crate::layout::layout_entry_block_builder::LayoutEntryBlockBuilder;
use crate::{AdmittedLayout, BlobId, BlobLength, LayoutEntryLimit, RegisteredStorageProfile};

/// The refusal the seam injects.
fn refusal() -> Option<TryReserveError> {
    Vec::<u8>::new().try_reserve_exact(usize::MAX).err()
}

fn pushed(count: usize) -> Result<LayoutEntryBlockBuilder, TryReserveError> {
    let mut builder = LayoutEntryBlockBuilder::new();
    for index in 0..count {
        builder.push(entry(index))?;
    }
    Ok(builder)
}

#[test]
fn a_refused_index_slot_for_a_filling_block_refuses_the_push_and_keeps_every_entry()
-> Result<(), TryReserveError> {
    let mut builder = pushed(1_023)?;
    // The 1,024th push fills the block: its only reservation is the index
    // slot the block moves into.
    refuse_reservation(1);
    assert_eq!(builder.push(entry(1_023)).err(), refusal());
    refuse_reservation(0);

    let owned = builder.finish()?;
    let blocks = owned.read();
    assert_eq!(blocks.len(), 1_023);
    assert_eq!(blocks.get(1_022), Some(entry(1_022)));
    assert_eq!(blocks.get(1_023), None);
    Ok(())
}

#[test]
fn each_refused_finishing_reservation_refuses_the_build() -> Result<(), TryReserveError> {
    // One entry in a 4-entry block: finish compacts the block (1st
    // reservation), reserves its index slot (2nd), then compacts the
    // 4-slot index (3rd).
    for ordinal in 1..=3 {
        let builder = pushed(1)?;
        refuse_reservation(ordinal);
        let outcome = builder.finish();
        refuse_reservation(0);
        assert_eq!(outcome.err(), refusal(), "finishing reservation {ordinal}");
    }
    let builder = pushed(1)?;
    refuse_reservation(4);
    let blocks = builder.finish();
    refuse_reservation(0);
    assert_eq!(
        blocks?.read().get(0),
        Some(entry(0)),
        "three reservations finish"
    );
    Ok(())
}

#[test]
fn a_refused_index_compaction_refuses_layout_admission_with_the_typed_error() -> Result<(), String>
{
    let target = BlobId::from_validated_parts(BlobLength::new(u64::from(LENGTH)), [0xa5; 32]);
    refuse_reservation(4);
    let outcome = AdmittedLayout::from_entries(
        target,
        RegisteredStorageProfile::FAST_CDC_64K_V1,
        [entry(0)].into_iter(),
        LayoutEntryLimit::MAXIMUM,
    );
    refuse_reservation(0);
    let expected = refusal().ok_or("the seam's refusal did not refuse")?;
    let observed = outcome.err().map(|error| format!("{error:?}"));
    let expected = LayoutValidationError::Allocation { source: expected };
    assert_eq!(observed, Some(format!("{expected:?}")));
    Ok(())
}
