//! The reference store and a durable snapshot holding the same generated
//! contents are indistinguishable over the same generated read history.
//!
//! Subject: product behaviour of both adapters at the `ContentReads` port.
//! Size: medium; one durable store per seed in an owned scratch directory.
//! Oracle: differential, class 4; neither adapter is trusted over the other.
//! The final-state assertions use the generated source bytes, class 1.

use std::collections::BTreeMap;
use std::error::Error;

use super::content_set::ContentSet;
use super::differential_law::indistinguishable;
use super::durable_population::{self, PopulatedDurable};
use super::history_generator::{generate, operations};
use super::observation::OutcomeClass;
use super::observed_reads::ObservedReads;
use super::recorded_seeds::{HISTORY_LENGTH, SEEDS};
use super::reference_population::{self, PopulatedReference};
use super::subjects::Subjects;

type TestResult = Result<(), Box<dyn Error>>;

/// Both adapters populated with the contents of one seed.
struct PopulatedPair {
    contents: ContentSet,
    reference: PopulatedReference,
    durable: PopulatedDurable,
}

fn populated_pair(law: &str, seed: u64) -> Result<PopulatedPair, Box<dyn Error>> {
    let contents = ContentSet::generate(seed)?;
    let reference = reference_population::populate(&contents)?;
    let durable =
        durable_population::populate(&format!("differential-{law}-{seed:016x}"), &contents)?;
    Ok(PopulatedPair {
        contents,
        reference,
        durable,
    })
}

/// Requires the reference store's commit receipts and the durable builder's
/// derivation to name every content identically.
///
/// The durable side of this check is `populated_store::identify`, a test
/// helper, not something the durable store reports: no durable writer
/// returns a commit receipt yet (#82). What the durable store itself reports
/// is compared by [`require_logical_state`] before the history, in the
/// history, and again after it.
fn require_equal_identities(seed: u64, pair: &PopulatedPair) {
    assert_eq!(
        pair.reference.stored, pair.durable.stored,
        "seed {seed:#018x}: a stored content is named differently \
         (left: reference commit receipt, right: durable builder derivation)"
    );
    assert_eq!(
        pair.reference.absent, pair.durable.absent,
        "seed {seed:#018x}: an absent content is named differently \
         (left: reference commit receipt, right: durable builder derivation)"
    );
}

/// Requires, at `moment`, each stored content present, reconstructed to its exact source
/// bytes under the identities named before the history, and each absent
/// content absent. Oracle: the generated source bytes.
fn require_logical_state<R: ObservedReads>(
    seed: u64,
    adapter: &str,
    view: &R,
    moment: &str,
    pair: &PopulatedPair,
) -> TestResult {
    for (content, identity) in pair.contents.stored().iter().zip(&pair.reference.stored) {
        let name = content.name();
        assert!(
            view.contains_blob(identity.target)?,
            "seed {seed:#018x}: the {adapter} adapter does not hold `{name}` {moment}"
        );
        let mut output = Vec::new();
        let receipt = R::reconstruction_evidence(view.reconstruct(identity.target, &mut output)?);
        assert!(
            output == content.bytes(),
            "seed {seed:#018x}: the {adapter} adapter does not reconstruct `{name}` to its \
             source bytes {moment}"
        );
        assert_eq!(
            (receipt.target(), receipt.layout_id()),
            (identity.target, identity.layout_id),
            "seed {seed:#018x}: the {adapter} adapter's receipt for `{name}` names other \
             identities than the reference commit receipt"
        );
    }
    for (content, identity) in pair.contents.absent().iter().zip(&pair.reference.absent) {
        assert!(
            !view.contains_blob(identity.target)?,
            "seed {seed:#018x}: the {adapter} adapter holds `{}` {moment}, which was never stored",
            content.name()
        );
    }
    Ok(())
}

/// Requires every outcome class to be witnessed, so agreement is not vacuous.
fn require_every_outcome(seed: u64, outcomes: &[OutcomeClass]) {
    let mut witnessed = BTreeMap::new();
    for outcome in outcomes {
        let count = witnessed.entry(*outcome).or_insert(0_usize);
        *count = count.saturating_add(1);
    }
    for required in OutcomeClass::REQUIRED {
        assert!(
            witnessed.get(&required).is_some_and(|count| *count > 0),
            "seed {seed:#018x}: no step of the history reached {required:?}; witnessed {witnessed:?}"
        );
    }
    assert_eq!(outcomes.len(), HISTORY_LENGTH, "seed {seed:#018x}");
}

/// Requires the two adapters to be indistinguishable over the history `seed` names.
fn require_agreement(seed: u64) -> TestResult {
    let pair = populated_pair("agreement", seed)?;
    require_equal_identities(seed, &pair);
    require_logical_state(
        seed,
        "durable",
        &pair.durable.snapshot,
        "before the history",
        &pair,
    )?;
    let subjects = Subjects::new(
        &pair.contents,
        &pair.reference.stored,
        &pair.reference.absent,
    )?;
    let history = operations(&generate(seed, &subjects, HISTORY_LENGTH)?);
    let outcomes = indistinguishable(
        seed,
        &history,
        &pair.reference.store,
        &pair.durable.snapshot,
    )?;
    require_every_outcome(seed, &outcomes);
    require_logical_state(
        seed,
        "reference",
        &pair.reference.store,
        "after the history",
        &pair,
    )?;
    require_logical_state(
        seed,
        "durable",
        &pair.durable.snapshot,
        "after the history",
        &pair,
    )?;
    Ok(())
}

#[test]
fn the_history_of_the_first_seed_cannot_tell_the_two_adapters_apart() -> TestResult {
    let [seed, ..] = SEEDS;
    require_agreement(seed)
}

#[test]
fn the_history_of_the_second_seed_cannot_tell_the_two_adapters_apart() -> TestResult {
    let [_, seed, _] = SEEDS;
    require_agreement(seed)
}

#[test]
fn the_history_of_the_third_seed_cannot_tell_the_two_adapters_apart() -> TestResult {
    let [.., seed] = SEEDS;
    require_agreement(seed)
}
