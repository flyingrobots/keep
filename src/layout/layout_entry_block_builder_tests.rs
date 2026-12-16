//! Laws for building entry blocks one entry at a time.
//!
//! Oracle: a plain `Vec` of the same pushed entries (class 3, the sequence
//! relation). Counts sit on both sides of the in-block doublings and of one,
//! two and three block boundaries.

use super::LayoutEntryBlockBuilder;
use crate::layout::LayoutEntry;
use crate::layout::layout_entry_blocks::LayoutEntryBlocks;
use crate::{ChunkId, ChunkLength, ChunkOffset};

const COUNTS: [usize; 11] = [0, 1, 4, 5, 513, 1_023, 1_024, 1_025, 2_048, 2_049, 3_073];
const LENGTH: u32 = 16_384;

fn entry(index: usize) -> LayoutEntry {
    let offset = u64::try_from(index)
        .ok()
        .and_then(|index| index.checked_mul(u64::from(LENGTH)))
        .unwrap_or(u64::MAX);
    let mut digest = [0_u8; 32];
    for (slot, byte) in digest.iter_mut().zip(offset.to_be_bytes()) {
        *slot = byte;
    }
    LayoutEntry::from_validated_parts(
        ChunkOffset::from_validated(offset),
        ChunkId::from_validated_parts(ChunkLength::from_validated(LENGTH), digest),
    )
}

/// The blocks built from `count` entries, with the same entries in a vector.
type Built = Result<(LayoutEntryBlocks, Vec<LayoutEntry>), Box<dyn std::error::Error>>;

fn built(count: usize) -> Built {
    let mut builder = LayoutEntryBlockBuilder::new();
    let mut oracle = Vec::new();
    for index in 0..count {
        builder.push(entry(index))?;
        oracle.push(entry(index));
    }
    Ok((builder.finish()?, oracle))
}

#[test]
fn built_blocks_hold_exactly_the_pushed_entries_in_order() -> Result<(), Box<dyn std::error::Error>>
{
    for count in COUNTS {
        let (owned, oracle) = built(count)?;
        let blocks = owned.read();
        assert_eq!(blocks.len(), oracle.len(), "length at {count}");
        for (index, expected) in oracle.iter().enumerate() {
            assert_eq!(
                blocks.get(index),
                Some(*expected),
                "entry {index} of {count}"
            );
        }
        assert_eq!(blocks.get(count), None, "one past the end of {count}");
        assert_eq!(blocks.get(usize::MAX), None, "far past the end of {count}");
    }
    Ok(())
}

#[test]
fn block_partition_point_equals_the_contiguous_partition_point()
-> Result<(), Box<dyn std::error::Error>> {
    for count in COUNTS {
        let (owned, oracle) = built(count)?;
        let blocks = owned.read();
        let bytes = u64::try_from(count)?.saturating_mul(u64::from(LENGTH));
        let half = bytes.checked_div(2).unwrap_or(0);
        let thresholds = [
            0,
            1,
            16_383,
            16_384,
            16_385,
            half,
            bytes,
            bytes.saturating_add(1),
        ];
        for threshold in thresholds {
            let below = |entry: &LayoutEntry| entry.offset().get() < threshold;
            assert_eq!(
                blocks.partition_point_by_offset(|offset| offset.get() < threshold),
                oracle.partition_point(below),
                "threshold {threshold} over {count} entries"
            );
        }
    }
    Ok(())
}

#[path = "layout_entry_block_allocation_refusal_tests.rs"]
mod allocation_refusal;
