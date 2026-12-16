//! Isolated heap-allocation evidence for streaming CDC.
//!
//! The law body lives in `tests/support/detector_allocation_law.rs` and is
//! shared with the large-input lane (`tests/large_input_lane.rs`), which
//! runs it at 256 MiB and 1 GiB in release. Here each input is fed to the
//! detector in one call, as this law always has.

#[path = "support/detector_allocation_law.rs"]
mod detector_allocation_law;
#[path = "support/large_input_sources.rs"]
mod large_input_sources;

use std::error::Error;
use std::io::Cursor;

use large_input_sources::{DETECTOR_SEED, deterministic_bytes};

const MINIMUM_INPUT_BYTES: usize = 16_384;
const REPRESENTATIVE_INPUT_BYTES: usize = 1_048_576;
const LARGE_INPUT_BYTES: usize = 4_194_304;

#[test]
fn detector_peak_heap_allocation_is_independent_of_input_length() -> Result<(), Box<dyn Error>> {
    for length in [
        MINIMUM_INPUT_BYTES,
        REPRESENTATIVE_INPUT_BYTES,
        LARGE_INPUT_BYTES,
    ] {
        let bytes = deterministic_bytes(DETECTOR_SEED, length)?;
        // One piece as long as the input: the detector sees it in one call.
        let mut piece = vec![0; length];
        detector_allocation_law::detector_allocates_nothing(
            &format!("{length} bytes"),
            &mut Cursor::new(bytes),
            &mut piece,
            0,
        )?;
    }
    Ok(())
}
