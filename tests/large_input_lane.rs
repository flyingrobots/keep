//! The large-input lane: the allocation laws at blob sizes too large for
//! the default suite, run in release by the `Large-input release lane` CI
//! job.
//!
//! Select it with the one switch, the `large-input-lane` cargo feature:
//!
//! ```text
//! cargo test --release --locked --features large-input-lane --test large_input_lane
//! ```
//!
//! Without the feature this target does not exist: an unfiltered `cargo
//! test` leaves it out silently, and naming it with `--test` is an error
//! that names the missing feature. Neither reports zero passing tests. In a
//! debug build every lane law is ignored with a reason naming that command,
//! so a debug run over all features (as the `Rust quality gates` job does)
//! lists them as ignored rather than spending minutes in unoptimized
//! hashing. The release test steps of that job and of `Native macOS
//! storage` name every other feature, so only the lane job runs the laws.
//!
//! The laws are the default targets' own bodies (`tests/support/`) at lane
//! sizes, so the oracles and bounds are unchanged:
//!
//! - `tests/transfer_pipeline_allocation_bound.rs` at 64 and 256 MiB. The
//!   copy transient law runs only where it passes today: at 1 GiB it
//!   measured 628,136 bytes, above its bound, and #422 retires it there.
//! - `tests/streaming_cdc_memory.rs` at 256 MiB and 1 GiB of pseudo-random
//!   input, streamed to the detector in 1 MiB pieces, and at 1 GiB of the
//!   high-chunk-count family, where every repetition must be one chunk.
//!
//! Adding a law is one `lane_law!` line naming the law and its body.
//! `docs/architecture/content-store/pipeline.md` ("The large-input lane")
//! describes how #422 and #423 add theirs, and `docs/testing/enforcement.md`
//! records the lane's budget.
//!
//! Size class: large by resource. One process and memory only: no
//! filesystem, network, spawned thread or sleep, but up to about 800 MiB of
//! resident memory for the 256 MiB copies (source, destination and input).

#[path = "support/detector_allocation_law.rs"]
mod detector_allocation_law;
#[path = "support/large_input_sources.rs"]
mod large_input_sources;
#[path = "support/transfer_allocation_bounds.rs"]
mod transfer_allocation_bounds;
#[path = "support/transfer_allocation_laws.rs"]
mod transfer_allocation_laws;

use std::error::Error;

use detector_allocation_law::detector_allocates_nothing;
use large_input_sources::{
    DETECTOR_SEED, RepeatingPatternReader, XorshiftReader, high_chunk_count_block,
};

const MEBIBYTE: usize = 1_048_576;
const GIBIBYTE: usize = 1_024 * MEBIBYTE;

/// Blob sizes of the transfer laws in the lane: four and sixteen times the
/// default suite's largest size.
const LANE_BLOB_BYTES: [usize; 2] = [64 * MEBIBYTE, 256 * MEBIBYTE];

/// Input lengths of the detector law over pseudo-random input.
const LANE_DETECTOR_BYTES: [usize; 2] = [256 * MEBIBYTE, GIBIBYTE];

/// The lane's high-chunk-count input is about this long: a whole number of
/// repetitions of the block, no more than this.
const LANE_HIGH_CHUNK_COUNT_BYTES: usize = GIBIBYTE;

/// How much of a streamed input the detector sees per call.
const LANE_PIECE_BYTES: usize = MEBIBYTE;

/// Declares one lane law: a test that runs `$body` in release and is
/// ignored, with the lane's command as the reason, in a debug build.
macro_rules! lane_law {
    ($law:ident => $body:expr) => {
        #[test]
        #[cfg_attr(
            debug_assertions,
            ignore = "release only: cargo test --release --locked --features large-input-lane --test large_input_lane"
        )]
        fn $law() -> Result<(), Box<dyn Error>> {
            $body
        }
    };
}

lane_law!(read_to_write_allocates_nothing_at_the_lane_blob_sizes => transfer_allocation_laws::read_to_write_allocates_nothing(&LANE_BLOB_BYTES));
lane_law!(copy_to_write_holds_its_transient_allocation_under_one_bound_at_the_lane_blob_sizes => transfer_allocation_laws::copy_to_write_transient_stays_under_the_bound(&LANE_BLOB_BYTES));
lane_law!(copy_to_write_leaves_only_the_blob_and_its_bookkeeping_allocated_at_the_lane_blob_sizes => transfer_allocation_laws::copy_to_write_retains_only_the_blob_and_its_bookkeeping(&LANE_BLOB_BYTES));
lane_law!(a_caller_owned_copy_loop_holds_the_whole_blob_at_every_lane_blob_size => transfer_allocation_laws::a_caller_owned_copy_loop_holds_the_whole_blob(&LANE_BLOB_BYTES));
lane_law!(detector_allocates_nothing_over_pseudo_random_input_at_the_lane_lengths => detector_over_pseudo_random_input());
lane_law!(detector_allocates_nothing_and_cuts_every_repetition_of_the_high_chunk_count_block => detector_over_the_high_chunk_count_family());

fn detector_over_pseudo_random_input() -> Result<(), Box<dyn Error>> {
    let mut piece = vec![0; LANE_PIECE_BYTES];
    for length in LANE_DETECTOR_BYTES {
        let mut input = XorshiftReader::new(DETECTOR_SEED, u64::try_from(length)?);
        detector_allocates_nothing(&format!("{length} bytes"), &mut input, &mut piece, 0)?;
    }
    Ok(())
}

fn detector_over_the_high_chunk_count_family() -> Result<(), Box<dyn Error>> {
    let block = high_chunk_count_block()?;
    let block_length = u32::try_from(block.len())?;
    let repetitions = LANE_HIGH_CHUNK_COUNT_BYTES
        .checked_div(block.len())
        .ok_or("the block is empty")?;
    let length = block
        .len()
        .checked_mul(repetitions)
        .ok_or("the family's length overflows")?;
    let mut input = RepeatingPatternReader::new(&block, u64::try_from(length)?)?;
    let mut piece = vec![0; LANE_PIECE_BYTES];
    let label = format!("{repetitions} repetitions of a {block_length}-byte block");
    let run = detector_allocates_nothing(&label, &mut input, &mut piece, block_length)?;
    // Oracle: the fixture seed was chosen so that a repetition is one chunk
    // of exactly the block's length; the detector restarts its fingerprint
    // at every cut, so what holds for three repetitions holds for all.
    let expected = u64::try_from(repetitions)?;
    assert_eq!(
        (run.spans, run.spans_of_counted_length),
        (expected, expected),
        "{label}: (spans, spans of the block's length)"
    );
    Ok(())
}
