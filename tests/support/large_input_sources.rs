//! This module owns the deterministic input sources of the allocation laws:
//! a pseudo-random stream and a repeating pattern, both readable without
//! allocating, and the high-chunk-count block whose seed is a committed
//! fixture.
#![allow(
    clippy::redundant_pub_crate,
    dead_code,
    reason = "sibling law modules consume these sources, and each allocation-law binary uses a different subset of them"
)]

use std::error::Error;
use std::io::{self, Read};

use keep::FastCdc;

/// Seed of the stream `tests/transfer_pipeline_allocation_bound.rs` uses.
pub(super) const TRANSFER_SEED: u64 = 0x9e37_79b9_7f4a_7c15;

/// Seed of the stream `tests/streaming_cdc_memory.rs` uses.
pub(super) const DETECTOR_SEED: u64 = 0x0123_4567_89ab_cdef;

/// Fixture: the seed of the high-chunk-count family. The family's block is
/// the first `FastCDC` chunk of the xorshift stream from this seed.
///
/// A first chunk does not always repeat as a chunk: the detector cuts
/// before the byte that satisfies its mask and starts the next chunk with
/// that byte, so a repetition cuts again only when the block's first byte
/// satisfies the mask where the original byte did. This seed was chosen on
/// 2026-12-16 as the one with the shortest first chunk that three
/// repetitions cut into exactly three chunks of its length, among the
/// 65,536 seeds `DETECTOR_SEED + i × 0x9e37_79b9_7f4a_7c15` (wrapping, `i`
/// from 1 to 65,536); it is `i = 62,342`.
pub(super) const HIGH_CHUNK_COUNT_SEED: u64 = 0x7ab8_1053_de70_afed;

/// Fixture: the length of that first chunk, recorded when the seed was
/// chosen: 663 bytes above `FastCdc::MINIMUM_CHUNK_LENGTH`, so 1 GiB of
/// repetitions is 62,987 chunks. A detector change that moves the cut
/// refuses the family instead of silently changing the chunk count the
/// lane exercises.
pub(super) const HIGH_CHUNK_COUNT_BLOCK_BYTES: usize = 17_047;

/// A pseudo-random byte stream of a stated length that allocates nothing.
///
/// Each byte is the low byte of a 64-bit xorshift (13, 7, 17) state, the
/// generator both allocation-law files have always used, so a stream with
/// their seed yields their bytes.
pub(super) struct XorshiftReader {
    state: u64,
    remaining: u64,
}

impl XorshiftReader {
    pub(super) const fn new(seed: u64, length: u64) -> Self {
        Self {
            state: seed,
            remaining: length,
        }
    }

    const fn next_byte(&mut self) -> u8 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 7;
        self.state ^= self.state << 17;
        let [byte, ..] = self.state.to_le_bytes();
        byte
    }
}

impl Read for XorshiftReader {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let count = bounded_count(buffer.len(), self.remaining);
        for byte in buffer.iter_mut().take(count) {
            *byte = self.next_byte();
        }
        self.remaining = self
            .remaining
            .saturating_sub(u64::try_from(count).unwrap_or(u64::MAX));
        Ok(count)
    }
}

/// A stream that repeats one borrowed pattern up to a stated length and
/// allocates nothing.
pub(super) struct RepeatingPatternReader<'a> {
    pattern: &'a [u8],
    position: usize,
    remaining: u64,
}

impl<'a> RepeatingPatternReader<'a> {
    /// Refuses an empty pattern, which could never fill a nonzero length.
    pub(super) fn new(pattern: &'a [u8], length: u64) -> io::Result<Self> {
        if pattern.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "a repeating pattern must be nonempty",
            ));
        }
        Ok(Self {
            pattern,
            position: 0,
            remaining: length,
        })
    }
}

impl Read for RepeatingPatternReader<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let count = bounded_count(buffer.len(), self.remaining);
        for byte in buffer.iter_mut().take(count) {
            let Some(&next) = self.pattern.get(self.position) else {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "pattern position escaped the pattern",
                ));
            };
            *byte = next;
            self.position = self.position.saturating_add(1);
            if self.position == self.pattern.len() {
                self.position = 0;
            }
        }
        self.remaining = self
            .remaining
            .saturating_sub(u64::try_from(count).unwrap_or(u64::MAX));
        Ok(count)
    }
}

fn bounded_count(capacity: usize, remaining: u64) -> usize {
    usize::try_from(remaining).map_or(capacity, |remaining| capacity.min(remaining))
}

/// Materializes `length` bytes of the xorshift stream from `seed`.
pub(super) fn deterministic_bytes(seed: u64, length: usize) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut bytes = vec![0; length];
    XorshiftReader::new(seed, u64::try_from(length)?).read_exact(&mut bytes)?;
    Ok(bytes)
}

/// Builds the high-chunk-count block: the first `FastCDC` chunk of the
/// xorshift stream from [`HIGH_CHUNK_COUNT_SEED`].
///
/// For this seed, repeating the block makes every repetition one chunk
/// (see [`HIGH_CHUNK_COUNT_SEED`]), so chunk count follows the repetition
/// count while the unique content stays one block.
///
/// # Errors
///
/// Refuses when the detector's first cut differs from the committed
/// [`HIGH_CHUNK_COUNT_BLOCK_BYTES`].
pub(super) fn high_chunk_count_block() -> Result<Vec<u8>, Box<dyn Error>> {
    let window = usize::try_from(FastCdc::MAXIMUM_CHUNK_LENGTH.get())?;
    let bytes = deterministic_bytes(HIGH_CHUNK_COUNT_SEED, window)?;
    let mut first = None;
    let mut detector = FastCdc::new();
    detector.feed(&bytes, |span| {
        first.get_or_insert(span);
    })?;
    let first = match first {
        Some(span) => span,
        None => detector.finish()?.ok_or("the window produced no chunk")?,
    };
    let length = usize::try_from(first.length().get())?;
    if length != HIGH_CHUNK_COUNT_BLOCK_BYTES {
        return Err(format!(
            "the first chunk of seed {HIGH_CHUNK_COUNT_SEED:#x} is {length} bytes, \
             the fixture records {HIGH_CHUNK_COUNT_BLOCK_BYTES}"
        )
        .into());
    }
    Ok(bytes
        .get(..length)
        .ok_or("the chunk escaped its window")?
        .to_vec())
}
