//! Field-complete segment-header corruption laws.
//!
//! The frozen ledger `conformance/segment-store/v1/mutations.tsv` is the single
//! source of the mutations and their exact refusals; this law applies every
//! segment-header row directly to the 64-byte header decoder.

use std::error::Error;

use keep::SegmentHeader;

use crate::mutation_ledger::{LEDGER, Record, parse_ledger, raw_record_row_count};
use crate::segment_header_outcome::segment_header_outcome;

#[test]
fn every_ledger_header_mutation_has_its_exact_header_refusal() -> Result<(), Box<dyn Error>> {
    let rows = parse_ledger(LEDGER).map_err(|error| format!("{error:?}"))?;
    let mut executed = 0_usize;
    for row in rows
        .iter()
        .filter(|row| row.record == Record::SegmentHeader)
    {
        let segment = row.mutated_segment()?;
        let header = segment
            .get(..SegmentHeader::ENCODED_LENGTH)
            .ok_or_else(|| format!("{}: fixture lacks its header", row.case))?;
        let outcome = match SegmentHeader::decode(header) {
            Ok(_admitted) => return Err(format!("{}: mutation was admitted", row.case).into()),
            Err(error) => segment_header_outcome(&error),
        };
        assert_eq!(outcome, row.expected_outcome, "{}", row.case);
        executed = executed
            .checked_add(1)
            .ok_or("executed row count overflow")?;
    }
    assert_eq!(executed, raw_record_row_count(LEDGER, "segment-header"));
    Ok(())
}
