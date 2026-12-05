//! An honest adapter written outside the crate, with its own receipt and
//! error types, passes the published read laws.
//!
//! Size: small. Oracle: specified; the toy adapter serves a fixed
//! in-memory buffer, so what it must emit is that buffer.

use keep::conformance::read_laws::{absence_refuses, ranges_exactly, reconstructs_exactly};

use super::law_outcome::{TestResult, range};
use super::toy_adapter::{Fault, TOY_ORACLE, ToyAdapter};

#[test]
fn an_honest_out_of_crate_adapter_reconstructs_exactly() -> TestResult {
    let toy = ToyAdapter::committing(Fault::None)?;
    reconstructs_exactly(&toy, toy.target(), toy.layout_id(), toy.content())?;
    Ok(())
}

#[test]
fn an_honest_out_of_crate_adapter_ranges_exactly() -> TestResult {
    let toy = ToyAdapter::committing(Fault::None)?;
    let ranges = [range(0, 64)?, range(2, 8)?, range(63, 1)?, range(64, 0)?];
    ranges_exactly(&toy, &TOY_ORACLE, toy.target(), toy.content(), &ranges)?;
    Ok(())
}

#[test]
fn an_honest_out_of_crate_adapter_refuses_absence() -> TestResult {
    let toy = ToyAdapter::committing(Fault::None)?;
    absence_refuses(&toy, &TOY_ORACLE, ToyAdapter::absent_target()?)?;
    Ok(())
}
