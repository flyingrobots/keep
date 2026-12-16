//! This module owns the deterministic reducer. Given a history on which two
//! views diverge, this module attempts to simplify it while preserving a
//! divergence. The result may be unchanged.
//!
//! It first removes runs of steps, halving the run length down to one step,
//! then simplifies each surviving operation: an unbounded sink, a smaller
//! sink budget, a shorter range, a lower offset. A candidate is kept only if
//! the caller's predicate still reports a divergence, so the result always
//! reproduces. It is a budget-bounded reduction, not a minimum, for two
//! reasons: a deletion that failed is not retried after a later deletion or
//! simplification succeeds, and the reducer replays at most [`REPLAY_BUDGET`]
//! operations in total, rejecting untried any candidate longer than the budget
//! left. A step whose deletion would still reproduce can therefore remain. The
//! reducer draws no random value.

use keep::{ByteLength, ByteOffset, ByteRange};

use super::output_sink::OutputSink;
use super::read_operation::ReadOperation;

/// The most operations the reducer replays, summed over every candidate.
pub(super) const REPLAY_BUDGET: usize = 8192;

/// Reduces `history` under `diverges`, which replays a candidate on both views.
pub(super) fn reduce(
    history: &[ReadOperation],
    diverges: &mut dyn FnMut(&[ReadOperation]) -> bool,
) -> Vec<ReadOperation> {
    let mut reducer = Reducer {
        diverges,
        remaining: REPLAY_BUDGET,
    };
    let mut steps = reducer.without_idle_steps(history.to_vec());
    for index in 0..steps.len() {
        reducer.simplify_step(&mut steps, index);
    }
    steps
}

struct Reducer<'predicate> {
    diverges: &'predicate mut dyn FnMut(&[ReadOperation]) -> bool,
    remaining: usize,
}

impl Reducer<'_> {
    /// Whether the candidate still diverges; false once the budget is spent.
    fn keeps(&mut self, candidate: &[ReadOperation]) -> bool {
        match self.remaining.checked_sub(candidate.len()) {
            Some(remaining) => {
                self.remaining = remaining;
                (self.diverges)(candidate)
            }
            None => false,
        }
    }

    /// Removes every run of steps the divergence does not need.
    fn without_idle_steps(&mut self, mut history: Vec<ReadOperation>) -> Vec<ReadOperation> {
        let mut run = history.len().div_ceil(2);
        while run >= 1 {
            let mut start = 0;
            while start < history.len() {
                let mut candidate = history.clone();
                candidate.drain(start..start.saturating_add(run).min(history.len()));
                if self.keeps(&candidate) {
                    history = candidate;
                } else {
                    start = start.saturating_add(run);
                }
            }
            if run == 1 {
                break;
            }
            run = run.div_ceil(2);
        }
        history
    }

    /// Replaces the step at `index` by simpler ones until none diverges.
    fn simplify_step(&mut self, history: &mut [ReadOperation], index: usize) {
        while let Some(simpler) = self.first_simpler(history, index) {
            if let Some(step) = history.get_mut(index) {
                *step = simpler;
            }
        }
    }

    fn first_simpler(&mut self, history: &[ReadOperation], index: usize) -> Option<ReadOperation> {
        let current = *history.get(index)?;
        simpler(current).into_iter().find(|candidate| {
            let mut replaced = history.to_vec();
            if let Some(step) = replaced.get_mut(index) {
                *step = *candidate;
            }
            self.keeps(&replaced)
        })
    }
}

/// Strictly simpler variants of one operation, simplest first.
fn simpler(operation: ReadOperation) -> Vec<ReadOperation> {
    let mut candidates = simpler_sinks(operation);
    candidates.extend(simpler_ranges(operation));
    candidates
}

/// The unbounded sink, then the same sink with smaller budgets.
fn simpler_sinks(operation: ReadOperation) -> Vec<ReadOperation> {
    let Some(sink) = operation
        .sink()
        .filter(|sink| *sink != OutputSink::Unbounded)
    else {
        return Vec::new();
    };
    let mut candidates = vec![operation.with_sink(OutputSink::Unbounded)];
    let budgets = sink.budget().map(toward_zero).unwrap_or_default();
    candidates.extend(
        budgets
            .into_iter()
            .map(|smaller| operation.with_sink(sink.with_budget(smaller))),
    );
    candidates
}

/// Shorter ranges, then the same end from a later start, then lower offsets.
fn simpler_ranges(operation: ReadOperation) -> Vec<ReadOperation> {
    let Some(requested) = operation.requested() else {
        return Vec::new();
    };
    let (offset, length) = (requested.offset().get(), requested.length().get());
    let shorter = toward_zero(length)
        .into_iter()
        .map(|length| (offset, length));
    // The same end with a later start: drops a prefix the divergence may not need.
    let later = toward_zero(length).into_iter().map(|kept| {
        let dropped = length.saturating_sub(kept);
        (offset.saturating_add(dropped), kept)
    });
    let lower = toward_zero(offset)
        .into_iter()
        .map(|offset| (offset, length));
    shorter
        .chain(later)
        .chain(lower)
        .filter_map(|(offset, length)| {
            ByteRange::new(ByteOffset::new(offset), ByteLength::new(length))
                .ok()
                .map(|range| operation.with_requested(range))
        })
        .collect()
}

/// Values below `value`, ascending: zero, then `value` less each halving of
/// itself down to one. Accepting the first that still diverges and repeating
/// is a bisection toward the smallest diverging coordinate.
fn toward_zero(value: u64) -> Vec<u64> {
    let mut smaller = Vec::new();
    let mut step = value;
    while step > 0 {
        smaller.push(value.saturating_sub(step));
        step >>= 1;
    }
    smaller
}
