//! This module owns turning a recorded log into a report.
//!
//! Pass 1 marks which allocation events produce a block that survives the
//! operation. Pass 2 replays the log, accumulating the live bytes of
//! non-surviving blocks (working memory) and recording its maximum, the
//! retained bytes, the live high water and one row per phase. Pass 3
//! replays up to the high-water step to list the transient blocks live
//! there. All byte arithmetic is checked.

use crate::allocation_event::AllocationEvent;
use crate::live_blocks::{Effect, LiveBlocks, survivors};
use crate::working_memory_report::{EventIndex, PhaseRow};
use crate::{MeterRefusal, PhaseLabel, WorkingMemoryReport};

/// A position between replay steps: an event and an effect within it.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Step {
    event: usize,
    effect: usize,
}

/// Running figures during pass 2.
struct Tally<'labels> {
    labels: &'labels [PhaseLabel],
    working: usize,
    working_high_water: usize,
    high_water: Option<Step>,
    live: usize,
    live_high_water: usize,
    retained: usize,
    preexisting_freed: usize,
    phases: Vec<PhaseRow>,
}

pub(super) fn analyse(
    events: &[AllocationEvent],
    labels: &[PhaseLabel],
) -> Result<WorkingMemoryReport, MeterRefusal> {
    let survives = survivors(events);
    let mut tally = Tally::new(labels)?;
    let mut blocks = LiveBlocks::new(&survives);
    for (event, recorded) in events.iter().enumerate() {
        let effects = blocks.apply(event, *recorded)?;
        for (effect, applied) in effects.iter().enumerate() {
            if let Some(applied) = applied {
                tally.apply(Step { event, effect }, *applied)?;
            }
        }
    }
    let composition = match tally.high_water {
        Some(step) => composition_at(events, &survives, step)?,
        None => Vec::new(),
    };
    Ok(WorkingMemoryReport {
        working_high_water: tally.working_high_water,
        high_water_event: tally.high_water.map(|step| EventIndex::new(step.event)),
        composition,
        retained: tally.retained,
        live_high_water: tally.live_high_water,
        preexisting_freed: tally.preexisting_freed,
        events: events.len(),
        phases: tally.phases,
    })
}

impl<'labels> Tally<'labels> {
    fn new(labels: &'labels [PhaseLabel]) -> Result<Self, MeterRefusal> {
        let initial = labels
            .first()
            .ok_or(MeterRefusal::UndecodableEvent { event: 0 })?;
        Ok(Self {
            labels,
            working: 0,
            working_high_water: 0,
            high_water: None,
            live: 0,
            live_high_water: 0,
            retained: 0,
            preexisting_freed: 0,
            phases: vec![row(*initial, 0, 0)],
        })
    }

    fn apply(&mut self, step: Step, effect: Effect) -> Result<(), MeterRefusal> {
        match effect {
            Effect::Admitted(block) => {
                self.live = add(self.live, block.size)?;
                self.live_high_water = self.live_high_water.max(self.live);
                if block.survives {
                    self.retained = add(self.retained, block.size)?;
                    if let Some(phase) = self.phases.last_mut() {
                        phase.retained = add(phase.retained, block.size)?;
                    }
                } else {
                    self.working = add(self.working, block.size)?;
                }
            }
            Effect::Retired(block) => {
                self.live = subtract(self.live, block.size)?;
                if !block.survives {
                    self.working = subtract(self.working, block.size)?;
                }
            }
            Effect::PreexistingFreed(size) => {
                self.preexisting_freed = add(self.preexisting_freed, size)?;
            }
            Effect::PhaseStarted(phase) => {
                let label = self
                    .labels
                    .get(phase)
                    .ok_or(MeterRefusal::UndecodableEvent { event: step.event })?;
                self.phases.push(row(*label, step.event, self.working));
            }
        }
        self.observe(step);
        Ok(())
    }

    fn observe(&mut self, step: Step) {
        if self.working > self.working_high_water {
            self.working_high_water = self.working;
            self.high_water = Some(step);
        }
        if let Some(phase) = self.phases.last_mut() {
            phase.working_high_water = phase.working_high_water.max(self.working);
        }
    }
}

/// The largest transient blocks live immediately after `stop`.
fn composition_at(
    events: &[AllocationEvent],
    survives: &[bool],
    stop: Step,
) -> Result<Vec<usize>, MeterRefusal> {
    let mut blocks = LiveBlocks::new(survives);
    let mut sizes = Vec::new();
    for (event, recorded) in events.iter().enumerate().take(stop.event.saturating_add(1)) {
        let effects = blocks.apply(event, *recorded)?;
        if event == stop.event {
            sizes.extend(blocks.transient_sizes());
            // `apply` already removed a reallocation's old block, but in the
            // model it is still live just after the new block is admitted.
            if let (0, [_, Some(Effect::Retired(old))]) = (stop.effect, effects)
                && !old.survives
            {
                sizes.push(old.size);
            }
        }
    }
    sizes.sort_unstable_by(|left, right| right.cmp(left));
    sizes.truncate(WorkingMemoryReport::COMPOSITION_BLOCKS);
    Ok(sizes)
}

const fn row(label: PhaseLabel, first_event: usize, working: usize) -> PhaseRow {
    PhaseRow {
        label,
        first_event: EventIndex::new(first_event),
        working_high_water: working,
        retained: 0,
    }
}

fn add(total: usize, size: usize) -> Result<usize, MeterRefusal> {
    total
        .checked_add(size)
        .ok_or(MeterRefusal::ByteCountOverflow)
}

fn subtract(total: usize, size: usize) -> Result<usize, MeterRefusal> {
    total
        .checked_sub(size)
        .ok_or(MeterRefusal::ByteCountOverflow)
}

/// Refusal laws over synthetic logs. A correct allocator client cannot
/// produce these histories on demand, so they are staged as events.
/// Oracle: `README.md`, invariant 5 (class 1).
#[cfg(test)]
mod tests {
    use super::analyse;
    use crate::allocation_event::AllocationEvent::{Allocated, Freed};
    use crate::{MeterRefusal, PhaseLabel};

    const LABELS: [PhaseLabel; 1] = [PhaseLabel::new("synthetic")];

    #[test]
    fn a_free_whose_size_differs_from_its_allocation_refuses() {
        let log = [
            Allocated {
                address: 0x1000,
                size: 64,
            },
            Freed {
                address: 0x1000,
                size: 96,
            },
        ];

        assert_eq!(
            analyse(&log, &LABELS),
            Err(MeterRefusal::InconsistentFree {
                event: 1,
                allocated: 64,
                freed: 96,
            })
        );
    }

    #[test]
    fn an_address_reused_while_still_live_in_the_log_refuses() {
        // The first block was freed on a thread the meter does not record,
        // and the allocator handed its address out again.
        let log = [
            Allocated {
                address: 0x2000,
                size: 64,
            },
            Allocated {
                address: 0x2000,
                size: 32,
            },
        ];

        assert_eq!(
            analyse(&log, &LABELS),
            Err(MeterRefusal::UnrecordedFree { event: 1 })
        );
    }
}
