//! This module owns the recorded seeds and stated bounds of the generated
//! laws, and the generated case one seed names over a reference store.
//!
//! The seeds are constants: a run consults no clock, environment or random
//! source, so a failure is replayed by running the same test again. There is
//! no lane that accumulates new seeds and no launcher that records a seed
//! outside the test process; with constant seeds nothing is lost in a crash,
//! and adding a seed is an edit to [`SEEDS`].

use std::error::Error;

use super::content_set::ContentSet;
use super::history_generator::{GeneratedStep, generate};
use super::reference_population::{PopulatedReference, populate};
use super::subjects::Subjects;

/// The seed the generator and fault-detection laws pin.
pub(super) const FIRST_SEED: u64 = 0x0000_0000_0000_0273;

/// The seeds every generated law runs. Each names one content set and one
/// history. More seeds add variety inside the classes, not classes.
pub(super) const SEEDS: [u64; 3] = [FIRST_SEED, 0x6b65_6570_2d72_6561, 0x1f2e_3d4c_5b6a_7988];

/// The number of steps in every generated history: the enumerated identity
/// steps, each class combination once, and the remainder drawn from the
/// combinations that complete a read of stored bytes.
pub(super) const HISTORY_LENGTH: usize = 384;

/// One seed's contents, reference store, subjects and history.
pub(super) struct ReferenceCase {
    /// The generated contents.
    pub(super) contents: ContentSet,
    /// The reference store holding the stored contents.
    pub(super) reference: PopulatedReference,
    /// What the history addresses, under the reference store's identities.
    pub(super) subjects: Subjects,
    /// The generated history.
    pub(super) steps: Vec<GeneratedStep>,
}

/// Generates the case `seed` names.
///
/// # Errors
///
/// Returns a generation or reference-population refusal.
pub(super) fn reference_case(seed: u64) -> Result<ReferenceCase, Box<dyn Error>> {
    let contents = ContentSet::generate(seed)?;
    let reference = populate(&contents)?;
    let subjects = Subjects::new(&contents, &reference.stored, &reference.absent)?;
    let steps = generate(seed, &subjects, HISTORY_LENGTH)?;
    Ok(ReferenceCase {
        contents,
        reference,
        subjects,
        steps,
    })
}
