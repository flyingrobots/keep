//! Laws for the bounded sample-admission facade the `transfer_samples` fuzz
//! target drives. They show the facade reaches admission on real evidence and
//! refuses at its bound, so a facade that always refuses cannot pass a
//! campaign merely by never panicking.

use std::error::Error;

use crate::{TransferSampleError, TransferSampleRecord};

const COMMITTED_RUN: &[u8] =
    include_bytes!("../../docs/audits/pr-landing-evidence/316/run-1/samples.tsv");

#[test]
fn the_fuzz_facade_admits_a_committed_run_at_its_exact_length() -> Result<(), Box<dyn Error>> {
    let exact = u64::try_from(COMMITTED_RUN.len())?;

    let outcome = TransferSampleRecord::read_samples_within(COMMITTED_RUN, exact);

    assert!(
        outcome.is_ok(),
        "a committed run of exactly the bound was refused: {:?}",
        outcome.as_ref().err()
    );
    let record = outcome?;
    let mut rewritten = Vec::new();
    record.write_samples(&mut rewritten)?;
    assert!(
        rewritten == COMMITTED_RUN,
        "admitted run did not rewrite to its bytes"
    );
    Ok(())
}

#[test]
fn the_fuzz_facade_refuses_a_committed_run_one_byte_past_its_bound() -> Result<(), Box<dyn Error>> {
    let short = u64::try_from(COMMITTED_RUN.len())?.saturating_sub(1);

    let outcome = TransferSampleRecord::read_samples_within(COMMITTED_RUN, short).map(|_| ());

    assert!(
        matches!(outcome, Err(TransferSampleError::InputTooLarge { limit }) if limit == short),
        "{outcome:?}"
    );
    Ok(())
}
