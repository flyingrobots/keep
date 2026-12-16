//! Range planning over admitted layouts of one block to the protocol maximum.
//!
//! Each iteration plans the same 256 one-byte ranges spread evenly over the
//! blob, so it measures the binary search over entry offsets. Layouts are
//! synthetic: every entry is 16,384 bytes, so the entry count is free of the
//! CDC detector (flyingrobots/keep#448 records the before and after).

#[path = "../tests/support/synthetic_layout_record.rs"]
#[allow(
    dead_code,
    clippy::redundant_pub_crate,
    reason = "the bench uses only the decoded-layout constructor of the shared test fixture"
)]
mod synthetic_layout_record;

use std::error::Error;

use divan::{Bencher, black_box};
use keep::{AdmittedLayout, ByteLength, ByteOffset, ByteRange};
use synthetic_layout_record::{SYNTHETIC_ENTRY_LENGTH, synthetic_layout};

const ENTRY_COUNTS: [u32; 3] = [1_024, 65_536, 1_048_576];
const RANGES: u64 = 256;

/// Refuses to benchmark at all when any layout cannot be built, so a
/// benchmark function never has to report a setup failure itself.
fn main() -> Result<(), Box<dyn Error>> {
    for count in ENTRY_COUNTS {
        let _layout = setup(count)?;
    }
    divan::main();
    Ok(())
}

type Setup = Result<(AdmittedLayout, Vec<ByteRange>), Box<dyn Error>>;

fn setup(count: u32) -> Setup {
    let layout = synthetic_layout(count)?;
    let length = u64::from(count)
        .checked_mul(u64::from(SYNTHETIC_ENTRY_LENGTH))
        .ok_or("blob length overflow")?;
    let stride = length.checked_div(RANGES).ok_or("no ranges")?;
    let ranges = (0..RANGES)
        .map(|step| {
            let offset = step.checked_mul(stride).ok_or("range offset overflow")?;
            Ok(ByteRange::new(ByteOffset::new(offset), ByteLength::new(1))?)
        })
        .collect::<Result<Vec<_>, Box<dyn Error>>>()?;
    Ok((layout, ranges))
}

#[divan::bench(args = ENTRY_COUNTS)]
fn plan_range(bencher: Bencher<'_, '_>, count: u32) {
    let Ok((layout, ranges)) = setup(count) else {
        return;
    };
    bencher.bench_local(|| {
        for range in &ranges {
            let _plan = black_box(layout.plan_range(black_box(*range)));
        }
    });
}
