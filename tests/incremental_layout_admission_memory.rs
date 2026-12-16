//! Heap evidence that staging admits layout entries without a span buffer.
//!
//! Subject: product behavior of `ReferenceStore::stage` (flyingrobots/keep#447).
//! Oracle: specified requirement (class 1), the issue's safe intermediate
//! state: the only transient that grows with the chunk count is the entry
//! vector's growth, 48 bytes times 1.5 times its capacity. A separate span
//! buffer adds its own 56-byte-per-slot term on top.
//!
//! The bound is per unit of capacity, not per chunk. The entry list doubles,
//! so its capacity is the chunk count rounded up to a power of two (the
//! pinned toolchain's `Vec` growth from a minimum of four), and just past a
//! power of two the list holds about three entries' worth of bytes per
//! chunk: at 513 chunks the capacity is 1,024. The counts measured include
//! 65 and 513 for that reason, and 512, where capacity equals the count.
//!
//! Size: medium-cost single process. It streams about 39 MiB from memory
//! once to seed and once to measure per chunk count, with no filesystem,
//! threads or network.

use std::error::Error;
use std::io::{self, Read};

use allocation_counter::{AllocationInfo, measure};
use keep::{LayoutEntry, LayoutEntryLimit, ReferenceStore, ReferenceStoreCapacity};

/// Length of the block whose repetition yields one chunk per four blocks.
const BLOCK_LENGTH: usize = 16_753;
/// Seed of the xorshift stream the block is cut from.
const BLOCK_SEED: u64 = 46;
const BLOCKS_PER_CHUNK: usize = 4;
const BASELINE_CHUNKS: usize = 64;
const MEASURED_CHUNKS: [usize; 3] = [65, 512, 513];
/// Fixed allocations independent of chunk count that may still differ
/// between two runs (none are expected; the slack keeps the law about the
/// per-capacity term).
const FIXED_SLACK_BYTES: usize = 1_024;

#[test]
fn staging_high_water_grows_by_at_most_the_entry_list_growth_over_its_capacity()
-> Result<(), Box<dyn Error>> {
    let block = xorshift_block()?;
    let mut store = ReferenceStore::new(ReferenceStoreCapacity::new(1 << 24));
    seed_chunks(&mut store, &block, BASELINE_CHUNKS)?;
    for chunks in MEASURED_CHUNKS {
        seed_chunks(&mut store, &block, chunks)?;
    }
    let baseline = deduplicated_staging_high_water(&store, &block, BASELINE_CHUNKS)?;
    for chunks in MEASURED_CHUNKS {
        let measured = deduplicated_staging_high_water(&store, &block, chunks)?;
        let extra_capacity = entry_capacity(chunks)
            .checked_sub(entry_capacity(BASELINE_CHUNKS))
            .ok_or("capacities out of order")?;
        let allowed = entry_growth_bytes(extra_capacity)?
            .checked_add(FIXED_SLACK_BYTES)
            .ok_or("bound overflow")?;
        let observed = measured
            .bytes_max
            .checked_sub(baseline.bytes_max)
            .ok_or("high water shrank with more chunks")?;
        assert!(
            observed <= u64::try_from(allowed)?,
            "staging {chunks} instead of {BASELINE_CHUNKS} chunks raised the heap high water by \
             {observed} bytes; the entry list's growth over {extra_capacity} more slots admits \
             {allowed} (high water {} vs {})",
            measured.bytes_max,
            baseline.bytes_max
        );
    }
    Ok(())
}

/// The entry list's capacity after `chunks` one-at-a-time pushes.
fn entry_capacity(chunks: usize) -> usize {
    chunks.next_power_of_two().max(4)
}

/// 1.5 entries of 48 bytes per slot of capacity: the old and new buffers
/// live together at the list's last doubling.
fn entry_growth_bytes(capacity: usize) -> Result<usize, Box<dyn Error>> {
    Ok(std::mem::size_of::<LayoutEntry>()
        .checked_mul(capacity)
        .and_then(|bytes| bytes.checked_mul(3))
        .and_then(|bytes| bytes.checked_div(2))
        .ok_or("entry growth overflow")?)
}

fn source_length(chunks: usize) -> Result<usize, Box<dyn Error>> {
    Ok(BLOCK_LENGTH
        .checked_mul(BLOCKS_PER_CHUNK)
        .and_then(|bytes| bytes.checked_mul(chunks))
        .ok_or("source length overflow")?)
}

fn seed_chunks(
    store: &mut ReferenceStore,
    block: &[u8],
    chunks: usize,
) -> Result<(), Box<dyn Error>> {
    let mut reader = RepeatingBlock::new(block, source_length(chunks)?);
    let _receipt = store
        .stage(&mut reader, LayoutEntryLimit::MAXIMUM)?
        .commit(store)?;
    Ok(())
}

/// Stages `chunks` chunks into a store that already holds every one of them,
/// so no payload is copied, and returns the measured staging allocations.
fn deduplicated_staging_high_water(
    store: &ReferenceStore,
    block: &[u8],
    chunks: usize,
) -> Result<AllocationInfo, Box<dyn Error>> {
    let mut reader = RepeatingBlock::new(block, source_length(chunks)?);
    let mut result = None;

    let observed = measure(|| {
        result = Some(store.stage(&mut reader, LayoutEntryLimit::MAXIMUM));
    });

    let staged = result.ok_or("allocation measurement did not run staging")??;
    assert_eq!(
        staged.layout().entry_view().len(),
        chunks,
        "fixture chunk count"
    );
    assert_eq!(
        staged.pending_chunk_count(),
        0,
        "fixture is not fully deduplicated"
    );
    // Retained heap is exactly one 48-byte entry per chunk plus one 16-byte
    // index slot per block of 1,024 entries (#448), so a retained copy of the
    // entries (or any other per-chunk structure kept after staging) fails
    // here. Growth slack never survives either way: the final compaction of
    // the last block and of the index goes through allocations that can
    // refuse with a typed error, where `into_boxed_slice` alone would shrink
    // through an infallible reallocation.
    let exact_entries = std::mem::size_of::<LayoutEntry>()
        .checked_mul(chunks)
        .and_then(|bytes| bytes.checked_add(chunks.div_ceil(1_024).checked_mul(16)?))
        .ok_or("retained formula overflow")?;
    assert_eq!(
        observed.bytes_current,
        i64::try_from(exact_entries)?,
        "staging {chunks} deduplicated chunks retained heap bytes other than its exact entry blocks and block index"
    );
    Ok(observed)
}

fn xorshift_block() -> Result<Vec<u8>, Box<dyn Error>> {
    let mut state = BLOCK_SEED;
    let mut block = Vec::new();
    block.try_reserve_exact(BLOCK_LENGTH)?;
    for _ in 0..BLOCK_LENGTH {
        state ^= state.wrapping_shl(13);
        state ^= state.wrapping_shr(7);
        state ^= state.wrapping_shl(17);
        block.push(u8::try_from(state & u64::from(u8::MAX))?);
    }
    Ok(block)
}

/// Reads `remaining` bytes of `block` repeated end to end.
struct RepeatingBlock<'a> {
    block: &'a [u8],
    position: usize,
    remaining: usize,
}

impl<'a> RepeatingBlock<'a> {
    const fn new(block: &'a [u8], remaining: usize) -> Self {
        Self {
            block,
            position: 0,
            remaining,
        }
    }
}

impl Read for RepeatingBlock<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let tail = self.block.get(self.position..).unwrap_or_default();
        let count = buffer.len().min(tail.len()).min(self.remaining);
        let (source, destination) =
            tail.get(..count)
                .zip(buffer.get_mut(..count))
                .ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "repeating block out of range")
                })?;
        destination.copy_from_slice(source);
        self.position = self.position.checked_add(count).unwrap_or(0);
        if self.position == self.block.len() {
            self.position = 0;
        }
        self.remaining = self.remaining.saturating_sub(count);
        Ok(count)
    }
}
