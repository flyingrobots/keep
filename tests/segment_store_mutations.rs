//! Frozen segment-store mutation ledger laws.
//!
//! Every row of `conformance/segment-store/v1/mutations.tsv` is applied to its
//! frozen fixture and decoded through the public complete-segment decoder; the
//! row's `expected_outcome` is the oracle.

#[path = "segment/format_oracle.rs"]
pub mod format_oracle;
#[path = "segment_store_mutations/ledger_refusal_laws.rs"]
mod ledger_refusal_laws;
#[path = "segment_store_mutations/mutation_ledger.rs"]
pub mod mutation_ledger;
#[path = "segment_store_mutations/mutation_ledger_row.rs"]
pub mod mutation_ledger_row;
#[path = "segment_store_mutations/mutation_recipe.rs"]
pub mod mutation_recipe;
#[path = "segment_store_mutations/segment_header_outcome.rs"]
pub mod segment_header_outcome;
mod support;

use std::error::Error;

use keep::{AdmittedSegment, LayoutEntryLimit, SegmentReadPolicy, SegmentRecordLimit};
use mutation_ledger::{LEDGER, Record, Stage, parse_ledger, raw_row_count};
use segment_header_outcome::segment_read_outcome;

/// Rows frozen by flyingrobots/keep#349. A change to the row count is a
/// reviewed ledger change, never a silent drop.
const FROZEN_ROW_COUNT: usize = 23;

#[test]
fn every_ledger_row_is_refused_with_its_exact_typed_outcome() -> Result<(), Box<dyn Error>> {
    let rows = parse_ledger(LEDGER).map_err(|error| format!("{error:?}"))?;
    let policy = SegmentReadPolicy::new(SegmentRecordLimit::MAXIMUM, LayoutEntryLimit::MAXIMUM);
    let mut executed = 0_usize;
    for row in &rows {
        let bytes = row.mutated_segment()?;
        let outcome = match (row.record, AdmittedSegment::decode(&bytes, policy)) {
            (_, Ok(_admitted)) => return Err(format!("{}: mutation was admitted", row.case).into()),
            (Record::SegmentHeader, Err(error)) => segment_read_outcome(&error),
        };
        assert_eq!(outcome, row.expected_outcome, "{}", row.case);
        executed = executed
            .checked_add(1)
            .ok_or("executed row count overflow")?;
    }
    assert_eq!(executed, raw_row_count(LEDGER));
    assert_eq!(executed, FROZEN_ROW_COUNT);
    Ok(())
}

#[test]
fn segment_header_rows_belong_to_the_framing_stage() -> Result<(), Box<dyn Error>> {
    let rows = parse_ledger(LEDGER).map_err(|error| format!("{error:?}"))?;
    let misstaged: Vec<&str> = rows
        .iter()
        .filter(|row| row.record == Record::SegmentHeader && row.stage != Stage::Framing)
        .map(|row| row.case.as_str())
        .collect();

    assert_eq!(misstaged, Vec::<&str>::new());
    Ok(())
}
