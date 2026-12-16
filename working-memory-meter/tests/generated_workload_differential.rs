//! Generated differential law: the meter agrees with an independent model of
//! the workload it measured.
//!
//! Subject: oracle calibration. Oracle: a small model (class 3) computes the
//! expected figures from the generated script of allocations, frees and
//! growths alone, never from the meter's log. The script is fully known
//! before it runs, so the model knows which blocks survive.
//!
//! Input classes: each script mixes allocations of 1 to 65,536 bytes, frees
//! and exact growths (reallocations) over 32 slots, 256 operations long.
//! Seeds are fixed and listed below, so every run replays them; no lane
//! accumulates new seeds yet. A failing seed is named in the assertion.
//!
//! Size class: small.

use std::hint::black_box;

use working_memory_meter::{EventCapacity, MeterRefusal, PhaseLabel, measure};

const SEEDS: [u64; 3] = [
    0x9e37_79b9_7f4a_7c15,
    0x0123_4567_89ab_cdef,
    0x0f0f_f0f0_1234_4321,
];
const SLOTS: usize = 32;
const OPERATIONS: usize = 256;
const LARGEST_BLOCK: u64 = 65_536;

#[derive(Clone, Copy, Debug)]
enum Operation {
    Allocate { slot: usize, size: usize },
    Free { slot: usize },
    Grow { slot: usize, size: usize },
}

/// Figures the model expects: working high water, retained, live high water.
type Figures = (usize, usize, usize);

struct Generator(u64);

impl Generator {
    fn below(&mut self, bound: u64) -> u64 {
        self.0 ^= self.0.wrapping_shl(13);
        self.0 ^= self.0.wrapping_shr(7);
        self.0 ^= self.0.wrapping_shl(17);
        self.0.checked_rem(bound).unwrap_or(0)
    }
}

fn script(seed: u64) -> Result<Vec<Operation>, Box<dyn std::error::Error>> {
    let mut generator = Generator(seed);
    let mut sizes = [0_usize; SLOTS];
    let mut operations = Vec::with_capacity(OPERATIONS);
    for _ in 0..OPERATIONS {
        let slot = usize::try_from(generator.below(u64::try_from(SLOTS)?))?;
        let size = usize::try_from(generator.below(LARGEST_BLOCK))?.saturating_add(1);
        let current = sizes.get_mut(slot).ok_or("slot out of range")?;
        let operation = match (*current, generator.below(3)) {
            (0, _) => Operation::Allocate { slot, size },
            (_, 0) => Operation::Free { slot },
            (held, _) => Operation::Grow {
                slot,
                size: held.saturating_add(size),
            },
        };
        *current = match operation {
            Operation::Allocate { size, .. } | Operation::Grow { size, .. } => size,
            Operation::Free { .. } => 0,
        };
        operations.push(operation);
    }
    Ok(operations)
}

/// Runs the script; the blocks still held are returned, so they survive.
fn run(operations: &[Operation], mut slots: Vec<Option<Vec<u8>>>) -> Vec<Option<Vec<u8>>> {
    for operation in operations {
        match *operation {
            Operation::Allocate { slot, size } => {
                if let Some(held) = slots.get_mut(slot) {
                    *held = Some(black_box(Vec::with_capacity(size)));
                }
            }
            Operation::Free { slot } => {
                if let Some(held) = slots.get_mut(slot) {
                    drop(black_box(held.take()));
                }
            }
            Operation::Grow { slot, size } => {
                if let Some(Some(block)) = slots.get_mut(slot) {
                    block.reserve_exact(size);
                }
            }
        }
    }
    slots
}

/// The independent model. A growth frees the old block after the new one
/// is allocated. A block survives when no later operation on its slot
/// frees or replaces it.
fn model(operations: &[Operation]) -> Result<Figures, &'static str> {
    let survives: Vec<bool> = operations
        .iter()
        .enumerate()
        .map(|(index, operation)| {
            let slot = slot_of(*operation);
            !matches!(operation, Operation::Free { .. })
                && !operations
                    .iter()
                    .skip(index.saturating_add(1))
                    .any(|later| slot_of(*later) == slot)
        })
        .collect();
    let mut held: [(usize, bool); SLOTS] = [(0, false); SLOTS];
    let (mut working, mut working_high, mut live, mut live_high, mut retained) = (0, 0, 0, 0, 0);
    for (operation, survivor) in operations.iter().zip(survives) {
        let entry = held
            .get_mut(slot_of(*operation))
            .ok_or("slot out of range")?;
        let (old_size, old_survives) = *entry;
        *entry = (0, false);
        if let Operation::Allocate { size, .. } | Operation::Grow { size, .. } = *operation {
            live = add(live, size)?;
            if survivor {
                retained = add(retained, size)?;
            } else {
                working = add(working, size)?;
            }
            *entry = (size, survivor);
        }
        live_high = live_high.max(live);
        working_high = working_high.max(working);
        live = live.checked_sub(old_size).ok_or("live underflow")?;
        if !old_survives {
            working = working.checked_sub(old_size).ok_or("working underflow")?;
        }
    }
    Ok((working_high, retained, live_high))
}

fn add(total: usize, size: usize) -> Result<usize, &'static str> {
    total.checked_add(size).ok_or("byte total overflow")
}

const fn slot_of(operation: Operation) -> usize {
    match operation {
        Operation::Allocate { slot, .. }
        | Operation::Free { slot }
        | Operation::Grow { slot, .. } => slot,
    }
}

#[test]
fn meter_figures_equal_an_independent_model_of_generated_workloads()
-> Result<(), Box<dyn std::error::Error>> {
    for seed in SEEDS {
        let operations = script(seed)?;
        let slots: Vec<Option<Vec<u8>>> = vec![None; SLOTS];

        let measured = measure(
            EventCapacity::new(4_096)?,
            PhaseLabel::new("script"),
            |_| run(&operations, slots),
        )
        .map_err(|refusal: MeterRefusal| format!("seed {seed:#x}: {refusal}"))?;

        let report = measured.report();
        let observed = (
            report.working_high_water(),
            report.retained(),
            report.live_high_water(),
        );
        assert_eq!(observed, model(&operations)?, "seed {seed:#x}");
        assert_eq!(report.preexisting_freed(), 0, "seed {seed:#x}");
    }
    Ok(())
}
