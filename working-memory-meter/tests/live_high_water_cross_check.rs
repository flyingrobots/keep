//! The meter's side of the cross-check against `allocation-counter`.
//!
//! Subject: oracle calibration. The meter's live high water must equal the
//! counter's `bytes_max` for one workload. `allocation_counter_cross_check`
//! asserts the counter's side against the same recorded constants.
//!
//! Size class: small.

mod cross_check_workload;

use working_memory_meter::{EventCapacity, MeterRefusal, PhaseLabel, measure};

#[test]
fn live_high_water_equals_allocation_counter_peak_for_the_same_workload() -> Result<(), MeterRefusal>
{
    let measured = measure(EventCapacity::new(64)?, PhaseLabel::new("workload"), |_| {
        cross_check_workload::run()
    })?;

    let report = measured.report();
    assert_eq!(
        report.live_high_water(),
        cross_check_workload::LIVE_HIGH_WATER
    );
    assert_eq!(report.retained(), cross_check_workload::RETAINED);
    Ok(())
}
