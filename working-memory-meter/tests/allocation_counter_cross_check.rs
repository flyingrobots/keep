//! The `allocation-counter` side of the meter cross-check.
//!
//! Subject: oracle calibration. This binary must not link
//! `working_memory_meter`: it uses `allocation-counter`'s global allocator,
//! and a binary has only one. `live_high_water_cross_check` asserts the
//! meter's side against the same recorded constants.
//!
//! Size class: small.

mod cross_check_workload;

use allocation_counter::measure;

#[test]
fn allocation_counter_peak_for_the_cross_check_workload_is_the_recorded_constant() {
    let mut retained = None;

    let observed = measure(|| retained = Some(cross_check_workload::run()));

    assert!(retained.is_some());
    assert_eq!(
        usize::try_from(observed.bytes_max).ok(),
        Some(cross_check_workload::LIVE_HIGH_WATER)
    );
    assert_eq!(
        usize::try_from(observed.bytes_current).ok(),
        Some(cross_check_workload::RETAINED)
    );
}
