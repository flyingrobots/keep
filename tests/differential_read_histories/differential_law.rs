//! This module owns the differential law itself: one history, two read
//! views, and either the outcomes they agreed on or a report of where a
//! caller could tell them apart.
//!
//! Neither view is the oracle. A disagreement is a finding about the pair:
//! the report carries both observations, the first divergent step of the
//! generated history by index, and a reduced history that still reproduces.
//!
//! Reduction starts from the first divergent step alone when that step
//! diverges by itself, so the reduced history normally shows the same fault
//! as the first divergence. It is a budget-bounded reduction: when the first step needs
//! earlier steps, or two faults are present, the reduced history may show a
//! different divergence, and the report says so.

use std::error::Error;
use std::fmt;

use super::history_reduction::reduce;
use super::history_runner::{Divergence, agreed_outcomes};
use super::observation::OutcomeClass;
use super::observed_reads::ObservedReads;
use super::read_operation::ReadOperation;

/// A disagreement between two read views, with its reproducing history.
pub(super) struct DivergenceReport {
    /// The seed the history was generated from.
    pub(super) seed: u64,
    /// The number of steps in the generated history.
    pub(super) generated_steps: usize,
    /// The first divergent step of the generated history.
    pub(super) first: Divergence,
    /// A reduced history on which the views still diverge.
    pub(super) reduced: Vec<ReadOperation>,
    /// The divergence observed when replaying the reduced history; `None`
    /// means the replay agreed, so the divergence is not a function of the
    /// history alone.
    pub(super) reduced_divergence: Option<Divergence>,
}

impl fmt::Display for DivergenceReport {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            formatter,
            "the two read views are distinguishable (seed {:#018x}, {} generated steps)",
            self.seed, self.generated_steps
        )?;
        writeln!(formatter, "first divergent generated {}", self.first)?;
        writeln!(
            formatter,
            "reduced reproducing history, {} step(s):",
            self.reduced.len()
        )?;
        for (index, operation) in self.reduced.iter().enumerate() {
            writeln!(formatter, "  [{index}] {operation}")?;
        }
        match &self.reduced_divergence {
            Some(divergence) => writeln!(formatter, "replayed, it diverges at {divergence}")?,
            None => writeln!(
                formatter,
                "replayed, it AGREED: the divergence depends on more than the history"
            )?,
        }
        writeln!(
            formatter,
            "the reduced history is a budget-bounded reduction, not a minimum, and may \
             show a different divergence than the first divergent step"
        )?;
        writeln!(
            formatter,
            "neither view is the oracle; a durable view is populated by the test builder \
             tests/support/populated_store.rs, which may itself be the cause"
        )?;
        write!(
            formatter,
            "replay: cargo test --locked --test differential_read_histories \
             (the seed is a constant of the test)"
        )
    }
}

/// A test that returns the report prints it as written, not escaped.
impl fmt::Debug for DivergenceReport {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, formatter)
    }
}

impl Error for DivergenceReport {}

/// Requires `left` and `right` to be indistinguishable over `history`.
///
/// # Errors
///
/// Returns the reduced report of the first divergence; otherwise the outcome
/// class the views agreed on at each step.
pub(super) fn indistinguishable<L, R>(
    seed: u64,
    history: &[ReadOperation],
    left: &L,
    right: &R,
) -> Result<Vec<OutcomeClass>, Box<DivergenceReport>>
where
    L: ObservedReads,
    R: ObservedReads,
{
    let first = match agreed_outcomes(history, left, right) {
        Ok(outcomes) => return Ok(outcomes),
        Err(first) => *first,
    };
    let mut diverges =
        |candidate: &[ReadOperation]| agreed_outcomes(candidate, left, right).is_err();
    // The first divergent step alone, when it diverges without its
    // predecessors, keeps the reduction on the fault first reported.
    let alone = [first.operation];
    let start = if diverges(&alone) {
        &alone[..]
    } else {
        history
    };
    let reduced = reduce(start, &mut diverges);
    let reduced_divergence = agreed_outcomes(&reduced, left, right)
        .err()
        .map(|divergence| *divergence);
    Err(Box::new(DivergenceReport {
        seed,
        generated_steps: history.len(),
        first,
        reduced,
        reduced_divergence,
    }))
}
