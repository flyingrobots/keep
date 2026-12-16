//! Reference commit allocation law, measured against the library as shipped:
//! committing staged work into the store that staged it allocates a constant
//! that does not grow with the number of unique chunks the work carries.
//!
//! Before #449 the commit moved every staged chunk into a second map and
//! freed the staging map, so for a moment it held two copies of the
//! per-unique-chunk index and allocated one new map entry per unique chunk.
//! Staging now builds its chunk set from individually boxed tree nodes and
//! commit moves those nodes into the store's index without allocating
//! (`src/adapters/reference/chunk_index.rs`, #459), and this law observes
//! that the commit's allocation no longer depends on the unique chunk count.
//!
//! Oracle (class 1, specified): the acceptance of flyingrobots/keep#449 sets
//! the sizes (16, 64 and 256 MiB of unique deterministic bytes, which chunk to
//! 221, 893 and 3,561 unique chunks) and requires the allocated byte total of
//! `commit` to be equal at every size and at most a stated constant. The
//! chunk counts are asserted as witnesses, so a generator or chunker change
//! that stops spanning the sixteenfold range fails the law instead of making
//! it vacuous. Allocation is counted per thread by `allocation-counter`.
//!
//! Size class: small. One process, memory only, no filesystem, network,
//! spawned thread or sleep. The input is generated while it is read, so the
//! law holds the staged chunks (at most 256 MiB) and never a second copy of
//! the input. The binary took 55 s in a debug build and 3 s in release on an
//! Apple M1 Pro: the time is unoptimized chunking and hashing of 336 MiB,
//! which the specified sizes require; the commit being measured is not the
//! cost. That is far above the milliseconds the standard asks of a small
//! test where practical; size names resources, not duration.

use std::error::Error;
use std::io::{self, Read};

use allocation_counter::measure;
use keep::{LayoutEntryLimit, ReferenceStore, ReferenceStoreCapacity};

const MEBIBYTE: usize = 1_048_576;

/// Unique input sizes from the acceptance of #449, with the unique chunk
/// count each produces under `fastcdc-64k-v1`.
const CASES: [(usize, usize); 3] = [
    (16 * MEBIBYTE, 221),
    (64 * MEBIBYTE, 893),
    (256 * MEBIBYTE, 3_561),
];

/// The most one commit into an empty store may allocate, in bytes.
///
/// Oracle: commit moves the staged chunk nodes without allocating, then
/// allocates one leaf node of the layout map and one node in each direction
/// of the blob index; none of those depends on the chunk count. Measured on
/// 2026-12-16 (debug and release, Apple M1 Pro) the commit allocated
/// 1,808 bytes at every size (2,808 with the interim #449 generation chain);
/// before #449 it allocated 24,280, 91,224 and 356,472 bytes. The bound is
/// 4,096 bytes: above both measurements, and far below the 24,280
/// bytes of the smallest case before adoption, so a commit that rebuilds the
/// chunk index entry by entry fails it at every size, as does one whose
/// allocation grows with the chunk count.
const COMMIT_BOUND: u64 = 4_096;

/// Streams the deterministic xorshift bytes used by the transfer pipeline
/// memory laws, one byte per state step, without materializing them.
struct DeterministicBytes {
    state: u64,
    remaining: usize,
}

impl DeterministicBytes {
    const fn new(length: usize) -> Self {
        Self {
            state: 0x9e37_79b9_7f4a_7c15,
            remaining: length,
        }
    }
}

impl Read for DeterministicBytes {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let mut written = 0_usize;
        for slot in buffer.iter_mut().take(self.remaining) {
            self.state ^= self.state << 13;
            self.state ^= self.state >> 7;
            self.state ^= self.state << 17;
            *slot = u8::try_from(self.state & 0xff).unwrap_or_default();
            written = written.saturating_add(1);
        }
        self.remaining = self.remaining.saturating_sub(written);
        Ok(written)
    }
}

/// Stages `length` deterministic bytes into an empty store, then measures
/// only the commit. Returns the unique chunk count and allocated bytes.
fn measured_commit(length: usize) -> Result<(usize, u64), Box<dyn Error>> {
    let capacity = ReferenceStoreCapacity::new(length.saturating_mul(2));
    let mut store = ReferenceStore::new(capacity);
    let staged = store.stage(
        &mut DeterministicBytes::new(length),
        LayoutEntryLimit::MAXIMUM,
    )?;
    let unique_chunks = staged.pending_chunk_count();
    let target = staged.target();
    let mut outcome = None;
    let observed = measure(|| {
        outcome = Some(staged.commit(&mut store));
    });
    let published = outcome.ok_or("no outcome")??;
    assert_eq!(published.target(), target);
    assert!(store.contains_blob(target));
    Ok((unique_chunks, observed.bytes_total))
}

#[test]
fn committing_staged_work_allocates_a_constant_independent_of_unique_chunk_count()
-> Result<(), Box<dyn Error>> {
    let mut observed = Vec::new();
    for (length, _expected_chunks) in CASES {
        observed.push(measured_commit(length)?);
    }
    let chunk_counts: Vec<usize> = observed.iter().map(|(chunks, _bytes)| *chunks).collect();
    let expected_counts: Vec<usize> = CASES.iter().map(|(_length, chunks)| *chunks).collect();
    assert_eq!(
        chunk_counts, expected_counts,
        "the inputs no longer span the specified unique chunk counts"
    );
    let first = observed.first().map(|(_chunks, bytes)| *bytes);
    assert!(
        observed
            .iter()
            .all(|(_chunks, bytes)| Some(*bytes) == first),
        "commit allocation varied with the unique chunk count: (chunks, bytes) {observed:?}"
    );
    assert!(
        observed
            .iter()
            .all(|(_chunks, bytes)| *bytes <= COMMIT_BOUND),
        "commit allocated above {COMMIT_BOUND} bytes: (chunks, bytes) {observed:?}"
    );
    Ok(())
}
