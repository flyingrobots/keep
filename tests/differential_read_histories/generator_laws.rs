//! The history generator is a function of its seed, visits every class
//! combination, and reaches every outcome class.
//!
//! Subject: tool behaviour of the generator; these laws establish nothing
//! about either adapter. Size: small.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

use super::history_generator::operations;
use super::history_runner::observe;
use super::identity_enumeration::enumerated;
use super::observation::OutcomeClass;
use super::recorded_seeds::{FIRST_SEED, HISTORY_LENGTH, SEEDS, reference_case};
use super::step_shape::{IdentityClass, StepShape};

type TestResult = Result<(), Box<dyn Error>>;

/// How often each outcome class is reached by the first recorded seed's
/// history on the reference store. Oracle: change detection, class 5; it
/// pins the generator, so a change to generation is a read diff here.
const FIRST_SEED_OUTCOMES: [(OutcomeClass, usize); 10] = [
    (OutcomeClass::Present, 6),
    (OutcomeClass::NotPresent, 16),
    (OutcomeClass::Reconstructed, 43),
    (OutcomeClass::RangeRead, 115),
    (OutcomeClass::EmptyRangeRead, 26),
    (OutcomeClass::BlobAbsent, 64),
    (OutcomeClass::LayoutAbsent, 64),
    (OutcomeClass::RangeOutOfBounds, 32),
    (OutcomeClass::OutputStalled, 9),
    (OutcomeClass::OutputFailed, 9),
];

/// The class combinations every history visits once.
const COMBINATIONS: usize = 171;
/// The steps that ask each of the five methods about each of 19 identities:
/// five stored, four absent, and two near-miss forms of each stored one.
const ENUMERATED_STEPS: usize = 95;
/// The steps of every history that name an identity no adapter holds: 74
/// class combinations and 70 enumerated steps.
const STEPS_NAMING_NO_HELD_IDENTITY: usize = 144;

#[test]
fn one_seed_names_exactly_one_content_set_and_history() -> TestResult {
    let [first, second, ..] = SEEDS;
    assert_eq!(first, FIRST_SEED);
    let once = reference_case(first)?;
    let again = reference_case(first)?;
    let other = reference_case(second)?;
    assert_eq!(once.contents, again.contents);
    assert_eq!(once.steps, again.steps);
    assert_ne!(once.contents, other.contents);
    assert_ne!(operations(&once.steps), operations(&other.steps));
    Ok(())
}

#[test]
fn every_seed_asks_every_method_about_every_identity() -> TestResult {
    for seed in SEEDS {
        let case = reference_case(seed)?;
        let enumerated = enumerated(&case.subjects)?;
        assert_eq!(enumerated.len(), ENUMERATED_STEPS, "seed {seed:#018x}");
        for step in &enumerated {
            assert!(
                case.steps.contains(step),
                "seed {seed:#018x}: the history lacks the enumerated step {}",
                step.operation
            );
        }
        let unheld = case
            .steps
            .iter()
            .filter(|step| step.shape.identity != IdentityClass::Stored)
            .count();
        assert_eq!(unheld, STEPS_NAMING_NO_HELD_IDENTITY, "seed {seed:#018x}");
    }
    Ok(())
}

#[test]
fn every_seed_visits_every_class_combination() -> TestResult {
    let every = StepShape::every().into_iter().collect::<BTreeSet<_>>();
    assert_eq!(
        every.len(),
        COMBINATIONS,
        "the documented number of class combinations"
    );
    for seed in SEEDS {
        let case = reference_case(seed)?;
        let visited = case
            .steps
            .iter()
            .map(|step| step.shape)
            .collect::<BTreeSet<_>>();
        assert_eq!(case.steps.len(), HISTORY_LENGTH, "seed {seed:#018x}");
        assert_eq!(visited, every, "seed {seed:#018x}");
    }
    Ok(())
}

#[test]
fn the_first_seed_reaches_each_outcome_class_this_often() -> TestResult {
    let seed = FIRST_SEED;
    let case = reference_case(seed)?;
    let mut reached = BTreeMap::new();
    for operation in operations(&case.steps) {
        let outcome = observe(&case.reference.store, operation).outcome();
        let count = reached.entry(outcome).or_insert(0_usize);
        *count = count.saturating_add(1);
    }
    assert_eq!(
        reached.into_iter().collect::<Vec<_>>(),
        FIRST_SEED_OUTCOMES,
        "outcome census of seed {seed:#018x} over {HISTORY_LENGTH} steps"
    );
    Ok(())
}
