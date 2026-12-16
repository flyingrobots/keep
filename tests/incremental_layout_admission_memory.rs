//! Heap evidence that staging admits layout entries without a span buffer.
//!
//! Subject: product behavior of `ReferenceStore::stage` (flyingrobots/keep#447).
//! Oracle: specified requirement (class 1). The only per-chunk structure the
//! issue admits while streaming is the retained entry list itself, whose
//! growth holds at most 1.5 entries per chunk at its high water. A separate
//! span buffer adds its own per-chunk term on top.
//!
//! Size: medium-cost single process. It streams about 34 MiB from memory
//! twice per chunk count, with no filesystem, threads or network.

use std::error::Error;
use std::io::{self, Read};

use allocation_counter::{AllocationInfo, measure};
use keep::{LayoutEntry, LayoutEntryLimit, ReferenceStore, ReferenceStoreCapacity};

/// Length of the block whose repetition yields one chunk per four blocks.
const BLOCK_LENGTH: usize = 16_753;
/// Seed of the xorshift stream the block is cut from.
const BLOCK_SEED: u64 = 46;
const BLOCKS_PER_CHUNK: usize = 4;
const FEW_CHUNKS: usize = 64;
const MANY_CHUNKS: usize = 512;
/// Fixed allocations independent of chunk count that may still differ
/// between two runs (none are expected; the slack keeps the law about the
/// per-chunk term).
const FIXED_SLACK_BYTES: usize = 1_024;

#[test]
fn staging_high_water_grows_by_at_most_the_entry_list_growth_per_chunk()
-> Result<(), Box<dyn Error>> {
    let block = xorshift_block()?;
    let mut store = ReferenceStore::new(ReferenceStoreCapacity::new(1 << 24));
    seed_chunks(&mut store, &block, FEW_CHUNKS)?;
    seed_chunks(&mut store, &block, MANY_CHUNKS)?;
    let few = deduplicated_staging_high_water(&store, &block, FEW_CHUNKS)?;
    let many = deduplicated_staging_high_water(&store, &block, MANY_CHUNKS)?;

    let extra_chunks = MANY_CHUNKS
        .checked_sub(FEW_CHUNKS)
        .ok_or("chunk counts out of order")?;
    let entry_growth_per_chunk = std::mem::size_of::<LayoutEntry>()
        .checked_mul(3)
        .and_then(|bytes| bytes.checked_div(2))
        .ok_or("entry growth overflow")?;
    let allowed = entry_growth_per_chunk
        .checked_mul(extra_chunks)
        .and_then(|bytes| bytes.checked_add(FIXED_SLACK_BYTES))
        .ok_or("bound overflow")?;
    let observed = many
        .bytes_max
        .checked_sub(few.bytes_max)
        .ok_or("high water shrank with more chunks")?;
    assert!(
        observed <= u64::try_from(allowed)?,
        "staging {MANY_CHUNKS} instead of {FEW_CHUNKS} chunks raised the heap high water by \
         {observed} bytes; the entry list's growth admits {allowed} (high water {} vs {})",
        many.bytes_max,
        few.bytes_max
    );
    Ok(())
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
