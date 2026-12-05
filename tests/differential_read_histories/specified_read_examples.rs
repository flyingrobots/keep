//! Named read examples whose outcome is written down from the read contract
//! and the generated source bytes, required of both adapters.
//!
//! Subject: product behaviour of both adapters at the `ContentReads` port.
//! Size: medium; one durable store in an owned scratch directory.
//! Oracle: specified, class 1: the source bytes and the port's stated laws
//! (exact bytes, exact layout, exact range, absence refused with nothing
//! written, a failed output keeps its accepted prefix, a read never flushes
//! its output). The generated law only shows the adapters agree; these
//! examples show what they agree on.

use std::error::Error;

use super::content_set::ContentSet;
use super::durable_population;
use super::history_runner::observe;
use super::observed_reads::ObservedReads;
use super::recorded_seeds::FIRST_SEED;
use super::reference_population;
use super::specified_example_catalogue::examples;
use super::specified_outcome::Example;
use super::specified_scene::Scene;

/// Requires `view` to show what each example specifies.
fn require_examples<R: ObservedReads>(adapter: &str, view: &R, examples: &[Example<'_>]) {
    for example in examples {
        let observed = observe(view, example.operation);
        assert!(
            example.specified.is_met_by(&observed),
            "the {adapter} adapter does not meet `{}` ({}): {observed:?}",
            example.name,
            example.operation
        );
    }
}

#[test]
fn both_adapters_meet_every_specified_read_example() -> Result<(), Box<dyn Error>> {
    let contents = ContentSet::generate(FIRST_SEED)?;
    let reference = reference_population::populate(&contents)?;
    let durable = durable_population::populate("differential-specified-examples", &contents)?;
    let scene = Scene::of(&contents, &reference.stored, &reference.absent)?;
    let examples = examples(&scene)?;
    assert_eq!(examples.len(), 18, "every named example is required");
    require_examples("reference", &reference.store, &examples);
    require_examples("durable", &durable.snapshot, &examples);
    Ok(())
}
