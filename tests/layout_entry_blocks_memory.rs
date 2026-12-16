//! Working-memory laws for segmented layout entry storage (flyingrobots/keep#448).
//!
//! Subject: product behavior of `AdmittedLayout::decode_record`, the public
//! path that builds a layout of any admissible length one entry at a time,
//! here up to the protocol maximum of 1,048,576 entries. Instrument:
//! `working-memory-meter`, which counts a block as working memory while it is
//! live if it is freed before the operation returns, and models every
//! reallocation as a new block allocated before the old one is freed. Each
//! measurement closure returns the completed layout, so the layout's own
//! blocks and index are classified as retained, never as transient. This
//! binary names only the meter, never `allocation-counter`.
//!
//! Oracles: the specified requirement (class 1) of #448, a 98,304-byte
//! working ceiling (24,576 bytes of in-block growth, 8,192 bytes of index
//! growth at the protocol maximum and 65,536 bytes of final compaction) and
//! retained metadata of exactly 48 bytes per entry plus 16 bytes per block of
//! 1,024; and the owner's independent exhaustive allocation model (class 2),
//! whose working high water at each measured count is pinned below. The
//! counts are the issue's: both sides of the in-block doublings, of one
//! block, of index growth past 512 blocks (524,801 and 525,825, the model's
//! first maxima) and of the protocol maximum (1,047,551, its last maximum).
//! The largest layout alone exercises only about half the worst case.
//!
//! Size: medium-cost single process with no filesystem, threads or network.
//! The largest cases build a 46 MiB record in memory before measuring.

pub(crate) mod support;

use std::error::Error;
use std::sync::OnceLock;

use keep::{AdmittedLayout, LayoutDecodePolicy, LayoutEntryLimit};
use support::synthetic_layout_record::synthetic_layout_record;
use working_memory_meter::{EventCapacity, PhaseLabel, WorkingMemoryReport, measure};

const BLOCK_ENTRIES: usize = 1_024;
const ENTRY_BYTES: usize = 48;
const BLOCK_INDEX_SLOT_BYTES: usize = 16;
/// In-block growth (half a block), index growth at the protocol maximum
/// (half an index of 1,024 slots) and the final compaction of the last block
/// and the index (one block plus a whole index), from #448.
const BLOCK_BOUND_BYTES: usize = 24_576 + 8_192 + 65_536;
/// About twice the largest build's allocation count, with headroom.
const EVENTS: usize = 1 << 16;
/// Entry counts and the working high water the owner's model predicts for
/// each when a full block is appended to the index after it is sealed
/// (`keep_448_results.txt`, "working(late)").
const MODELED: [(u32, usize); 14] = [
    (0, 0),
    (1, 192),
    (512, 18_432),
    (513, 73_728),
    (1_023, 73_728),
    (1_024, 36_864),
    (1_025, 36_864),
    (65_536, 37_376),
    (524_801, 81_920),
    (525_825, 90_112),
    (1_047_551, 90_112),
    (1_047_552, 53_248),
    (1_048_575, 73_728),
    (1_048_576, 45_056),
];
/// A count at which the model's worst case, 90,112 bytes, is reached.
const WORST_CASE_COUNT: u32 = 1_047_551;

/// One measured build: its entry count and what the meter reported.
struct Observation {
    count: u32,
    report: WorkingMemoryReport,
}

#[test]
fn building_a_layout_holds_transient_memory_under_the_block_bound() -> Result<(), Box<dyn Error>> {
    for observation in observations()? {
        check_block_bound(observation.count, &observation.report)?;
    }
    Ok(())
}

#[test]
fn layout_retained_metadata_is_48_bytes_per_entry_plus_the_block_index()
-> Result<(), Box<dyn Error>> {
    for observation in observations()? {
        let entries = usize::try_from(observation.count)?;
        let blocks = entries.div_ceil(BLOCK_ENTRIES);
        let expected = entries
            .checked_mul(ENTRY_BYTES)
            .and_then(|bytes| bytes.checked_add(blocks.checked_mul(BLOCK_INDEX_SLOT_BYTES)?))
            .ok_or("retained formula overflow")?;
        assert_eq!(
            observation.report.retained(),
            expected,
            "retained bytes of a {entries}-entry layout ({blocks} blocks)"
        );
    }
    Ok(())
}

#[test]
fn building_a_layout_reaches_exactly_the_modeled_working_high_water() -> Result<(), Box<dyn Error>>
{
    for (observation, (count, modeled)) in observations()?.iter().zip(MODELED) {
        assert_eq!(observation.count, count, "observation order");
        assert_eq!(
            observation.report.working_high_water(),
            modeled,
            "working high water of a {count}-entry build against the owner's model \
             (largest transient blocks {:?})",
            observation.report.composition()
        );
    }
    Ok(())
}

/// Calibration, not product evidence: an extra transient allocation held
/// across a build that reaches the modeled worst case, sized to put working
/// high water one byte past the ceiling, must make the bound law refuse, and
/// one byte less must not.
#[test]
fn the_block_bound_law_refuses_one_byte_past_the_ceiling_at_a_worst_case_growth_point()
-> Result<(), Box<dyn Error>> {
    let record = synthetic_layout_record(WORST_CASE_COUNT)?;
    let unloaded = measured_build(&record, WORST_CASE_COUNT, 0)?;
    let headroom = BLOCK_BOUND_BYTES
        .checked_sub(unloaded.working_high_water())
        .ok_or("the unloaded build already exceeds the ceiling")?;
    let past = headroom.checked_add(1).ok_or("extra size overflow")?;

    let at_ceiling = measured_build(&record, WORST_CASE_COUNT, headroom)?;
    let over_ceiling = measured_build(&record, WORST_CASE_COUNT, past)?;

    assert_eq!(at_ceiling.working_high_water(), BLOCK_BOUND_BYTES);
    assert!(check_block_bound(WORST_CASE_COUNT, &at_ceiling).is_ok());
    assert_eq!(
        over_ceiling.working_high_water(),
        BLOCK_BOUND_BYTES.checked_add(1).ok_or("bound overflow")?
    );
    assert!(check_block_bound(WORST_CASE_COUNT, &over_ceiling).is_err());
    Ok(())
}

/// The transient law for one build.
fn check_block_bound(count: u32, report: &WorkingMemoryReport) -> Result<(), String> {
    if report.working_high_water() <= BLOCK_BOUND_BYTES {
        return Ok(());
    }
    Err(format!(
        "building {count} entries held {} working bytes; the block bound is \
         {BLOCK_BOUND_BYTES} (largest transient blocks {:?})",
        report.working_high_water(),
        report.composition()
    ))
}

/// Measures each modeled count once for every law in this binary.
fn observations() -> Result<&'static [Observation], Box<dyn Error>> {
    static OBSERVATIONS: OnceLock<Result<Vec<Observation>, String>> = OnceLock::new();
    let observed = OBSERVATIONS.get_or_init(|| {
        MODELED
            .iter()
            .map(|(count, _)| observe(*count).map_err(|error| error.to_string()))
            .collect()
    });
    Ok(observed.as_ref().map_err(String::as_str)?)
}

fn observe(count: u32) -> Result<Observation, Box<dyn Error>> {
    let record = synthetic_layout_record(count)?;
    let report = measured_build(&record, count, 0)?;
    Ok(Observation { count, report })
}

/// Decodes `record` under the meter while an `extra`-byte transient block is
/// live throughout, checks the layout's length, and returns the report.
///
/// The closure returns the completed layout, so the meter classifies the
/// layout's allocations as retained.
fn measured_build(
    record: &[u8],
    count: u32,
    extra: usize,
) -> Result<WorkingMemoryReport, Box<dyn Error>> {
    let policy = LayoutDecodePolicy::new(LayoutEntryLimit::MAXIMUM);
    let measured = measure(
        EventCapacity::new(EVENTS)?,
        PhaseLabel::new("build"),
        |_phase| {
            let mut held = Vec::<u8>::new();
            let reserved = held.try_reserve_exact(extra);
            let layout = AdmittedLayout::decode_record(record, policy);
            drop(std::hint::black_box(held));
            reserved.map(|()| layout)
        },
    )?;
    let (layout, report) = measured.into_parts();
    assert_eq!(layout??.entry_view().len(), usize::try_from(count)?);
    Ok(report)
}
