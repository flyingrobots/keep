//! The adapter identity laws name every case the corpus freezes.
//!
//! Size: small. Oracle: specified; the staging and durable laws each name
//! exactly these four cases, so a row added to
//! `conformance/layout/v1/layouts.tsv` fails here until it gets its laws.

use std::error::Error;

use crate::support::field;

const LAYOUTS: &str = include_str!("../../conformance/layout/v1/layouts.tsv");

/// The cases the staging and durable laws name, in corpus order.
const LAWFUL_CASES: [&str; 4] = ["empty", "one-zero", "max-plus-one-zeros", "zeros-long"];

#[test]
fn every_frozen_layout_case_has_its_adapter_laws() -> Result<(), Box<dyn Error>> {
    let frozen = LAYOUTS
        .lines()
        .skip(2)
        .map(|row| field(row, 0))
        .collect::<Result<Vec<_>, _>>()?;
    assert_eq!(
        frozen, LAWFUL_CASES,
        "layouts.tsv freezes cases the adapter identity laws do not name, or the reverse"
    );
    Ok(())
}
