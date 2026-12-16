//! Calibration laws for the working-memory meter.
//!
//! Subject: oracle calibration. These laws show that the meter detects the
//! patterns the peak-minus-retained metric misses. They establish nothing
//! about Keep storage.
//!
//! Oracle: the specified definitions (class 1). Every workload allocates
//! exact requested sizes with `Vec::<u8>::with_capacity`, so the expected
//! figures follow from the definitions in `README.md` by hand.
//!
//! Size class: small, except `other_threads_are_not_recorded`, which starts
//! one helper thread and is medium. No filesystem, network or sleep.
//! Measurements serialize on the meter's session lock, so the laws can run
//! on parallel test threads.

use std::hint::black_box;
use std::sync::mpsc;
use std::thread;

use working_memory_meter::{EventCapacity, MeterRefusal, PhaseLabel, PhaseRow, measure};

const OPERATION: PhaseLabel = PhaseLabel::new("operation");

const fn capacity() -> Result<EventCapacity, MeterRefusal> {
    EventCapacity::new(1_024)
}

fn block(size: usize) -> Vec<u8> {
    black_box(Vec::with_capacity(size))
}

#[test]
fn zeroed_block_counts_while_live_and_its_free_is_credited() -> Result<(), MeterRefusal> {
    const ZEROED: usize = 32_768;
    const RETAINED: usize = 1_024;

    // `vec![0; n]` allocates through `GlobalAlloc::alloc_zeroed`.
    let measured = measure(capacity()?, OPERATION, |_| {
        drop(black_box(vec![0_u8; ZEROED]));
        black_box(vec![0_u8; RETAINED])
    })?;

    let report = measured.report();
    assert_eq!(report.working_high_water(), ZEROED);
    assert_eq!(report.composition(), [ZEROED]);
    assert_eq!(report.retained(), RETAINED);
    assert_eq!(report.preexisting_freed(), 0);
    Ok(())
}

#[test]
fn early_freed_block_counts_in_full_while_live() -> Result<(), MeterRefusal> {
    const EARLY: usize = 65_536;
    const RETAINED: usize = 4_096;

    let measured = measure(capacity()?, OPERATION, |_| {
        drop(block(EARLY));
        block(RETAINED)
    })?;

    let report = measured.report();
    assert_eq!(report.working_high_water(), EARLY);
    assert_eq!(report.retained(), RETAINED);
    assert_eq!(report.composition(), [EARLY]);
    Ok(())
}

#[test]
fn overlapping_block_adds_to_the_live_transient() -> Result<(), MeterRefusal> {
    const FIRST: usize = 65_536;
    const OVERLAPPING: usize = 16_384;
    // Larger than both transients together, so a metric that subtracts what
    // is retained from the peak reads zero here.
    const RETAINED: usize = 131_072;

    let measured = measure(capacity()?, OPERATION, |_| {
        let first = block(FIRST);
        let overlapping = block(OVERLAPPING);
        drop(overlapping);
        drop(first);
        block(RETAINED)
    })?;

    let report = measured.report();
    assert_eq!(report.working_high_water(), FIRST + OVERLAPPING);
    assert_eq!(report.composition(), [FIRST, OVERLAPPING]);
    assert_eq!(report.retained(), RETAINED);
    Ok(())
}

#[test]
fn realloc_growth_counts_old_and_new_together() -> Result<(), MeterRefusal> {
    const BEFORE: usize = 4_096;
    const AFTER: usize = 16_384;

    let measured = measure(capacity()?, OPERATION, |_| {
        let mut grown = block(BEFORE);
        grown.reserve_exact(AFTER);
        drop(black_box(grown));
    })?;

    // Modelled as alloc(new) then free(old) even when the allocator grows
    // the block in place, so the figure is the same on every allocator.
    let report = measured.report();
    assert_eq!(report.working_high_water(), BEFORE + AFTER);
    assert_eq!(report.composition(), [AFTER, BEFORE]);
    assert_eq!(report.retained(), 0);
    Ok(())
}

#[test]
fn blocks_allocated_before_measurement_are_never_credited_when_freed() -> Result<(), MeterRefusal> {
    const PREEXISTING: usize = 262_144;
    const TRANSIENT: usize = 4_096;
    let preexisting = block(PREEXISTING);

    let measured = measure(capacity()?, OPERATION, move |_| {
        drop(preexisting);
        drop(block(TRANSIENT));
    })?;

    let report = measured.report();
    assert_eq!(report.working_high_water(), TRANSIENT);
    assert_eq!(report.live_high_water(), TRANSIENT);
    assert_eq!(report.preexisting_freed(), PREEXISTING);
    assert_eq!(report.retained(), 0);
    Ok(())
}

#[test]
fn other_threads_are_not_recorded() -> Result<(), Box<dyn std::error::Error>> {
    const OTHER_THREAD_BLOCK: usize = 8_388_608;
    const OWN_BLOCK: usize = 65_536;
    let (start, started) = mpsc::sync_channel::<()>(1);
    let (finish, finished) = mpsc::sync_channel::<()>(1);
    let helper = thread::spawn(move || {
        while started.recv().is_ok() {
            drop(block(OTHER_THREAD_BLOCK));
            if finish.send(()).is_err() {
                break;
            }
        }
    });
    // Warm both channels outside the measurement so their lazily created
    // state is not attributed to the operation.
    start.send(())?;
    finished.recv()?;

    let measured = measure(capacity()?, OPERATION, |_| {
        let own = block(OWN_BLOCK);
        let handshake = start.send(()).map(|()| finished.recv());
        drop(own);
        handshake
    })?;
    drop(start);
    let joined = helper.join();

    let (handshake, report) = measured.into_parts();
    handshake?.map_err(|_| "the helper thread stopped before allocating")?;
    assert!(joined.is_ok(), "the helper thread panicked");
    assert_eq!(report.working_high_water(), OWN_BLOCK);
    assert!(report.live_high_water() < OTHER_THREAD_BLOCK);
    Ok(())
}

#[test]
fn log_overflow_refuses_instead_of_approximating() -> Result<(), MeterRefusal> {
    const BOXES: usize = 8;

    let refused = measure(EventCapacity::new(4)?, OPERATION, |_| {
        for value in 0..BOXES {
            drop(black_box(Box::new(value)));
        }
    });

    // Each box is one allocation and one free.
    assert_eq!(
        refused.map(|measured| measured.into_parts().1),
        Err(MeterRefusal::LogCapacityExceeded {
            capacity: 4,
            attempted: 2 * BOXES,
        })
    );
    Ok(())
}

#[test]
fn a_measurement_inside_a_measured_operation_refuses() -> Result<(), MeterRefusal> {
    let measured = measure(capacity()?, OPERATION, |_| {
        measure(capacity()?, OPERATION, |_| ()).map(|inner| inner.into_parts().1)
    })?;

    assert_eq!(*measured.output(), Err(MeterRefusal::NestedMeasurement));
    Ok(())
}

#[test]
fn phase_rows_partition_the_operation() -> Result<(), MeterRefusal> {
    const STAGE: PhaseLabel = PhaseLabel::new("stage");
    const COMMIT: PhaseLabel = PhaseLabel::new("commit");
    const FINISH: PhaseLabel = PhaseLabel::new("finish");

    let measured = measure(capacity()?, STAGE, |phases| {
        drop(block(8_192));
        let staged = block(1_024);
        phases.begin(COMMIT);
        drop(block(32_768));
        let committed = block(2_048);
        phases.begin(FINISH);
        (staged, committed, block(512))
    })?;

    let report = measured.report();
    let rows: Vec<_> = report
        .phases()
        .iter()
        .map(|row| (row.label(), row.working_high_water(), row.retained()))
        .collect();
    assert_eq!(
        rows,
        [
            (STAGE, 8_192, 1_024),
            (COMMIT, 32_768, 2_048),
            (FINISH, 0, 512)
        ]
    );
    let retained: usize = report.phases().iter().map(PhaseRow::retained).sum();
    assert_eq!(retained, report.retained());
    let highest = report
        .phases()
        .iter()
        .map(PhaseRow::working_high_water)
        .max();
    assert_eq!(highest, Some(report.working_high_water()));
    let starts: Vec<_> = report
        .phases()
        .iter()
        .map(|row| row.first_event().get())
        .collect();
    assert!(
        starts.is_sorted_by(|earlier, later| earlier < later),
        "{starts:?}"
    );
    Ok(())
}
