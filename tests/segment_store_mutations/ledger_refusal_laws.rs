//! Laws that the ledger parser refuses malformed ledgers with exact typed
//! errors, so a damaged table cannot silently drop or misapply a row.

use crate::mutation_ledger::{LEDGER, LedgerError, parse_ledger};

const HEADER: &str = "keep.segment-store-mutations/v1\ncase\trecord\tbase_fixture\toperation\toffset\tspan_length\tparameter\tchecksum_posture\texpected_outcome\tstage\trequirement\n";
const ROW_A: &str = "a\tsegment-header\tempty-segment.hex\treplace-v1\t18\t2\t0001\tpreserve-v1\tx\tframing\tKEEP-SEGMENT-006\n";
const ROW_B: &str = "b\tsegment-header\tempty-segment.hex\treplace-v1\t18\t2\t0001\tpreserve-v1\tx\tframing\tKEEP-SEGMENT-006\n";

fn refusal(text: &str) -> Option<LedgerError> {
    parse_ledger(text).err()
}

#[test]
fn frozen_ledger_is_admitted() {
    assert_eq!(refusal(LEDGER), None);
}

#[test]
fn duplicate_case_is_refused() {
    let text = [HEADER, ROW_A, ROW_A].concat();
    assert_eq!(
        refusal(&text),
        Some(LedgerError::DuplicateCase {
            line: 4,
            case: "a".to_owned()
        })
    );
}

#[test]
fn unsorted_cases_are_refused() {
    let text = [HEADER, ROW_B, ROW_A].concat();
    assert_eq!(
        refusal(&text),
        Some(LedgerError::Unsorted {
            line: 4,
            previous: "b".to_owned(),
            observed: "a".to_owned()
        })
    );
}

#[test]
fn unknown_operation_is_refused() {
    let text = [HEADER, &ROW_A.replace("replace-v1", "insert-v1")].concat();
    assert_eq!(
        refusal(&text),
        Some(LedgerError::UnknownValue {
            line: 3,
            column: "operation",
            observed: "insert-v1".to_owned()
        })
    );
}

#[test]
fn span_past_the_last_header_byte_is_refused() {
    let text = [HEADER, &ROW_A.replace("\t18\t2\t", "\t63\t2\t")].concat();
    assert_eq!(
        refusal(&text),
        Some(LedgerError::OffsetOutOfRange {
            line: 3,
            offset: 63,
            span_length: 2,
            record_end: 64
        })
    );
}

#[test]
fn noncanonical_offset_is_refused() {
    let text = [HEADER, &ROW_A.replace("\t18\t", "\t018\t")].concat();
    assert_eq!(
        refusal(&text),
        Some(LedgerError::NoncanonicalInteger {
            line: 3,
            column: "offset",
            observed: "018".to_owned()
        })
    );
}

#[test]
fn parameter_width_must_equal_the_span() {
    let text = [HEADER, &ROW_A.replace("\t0001\t", "\t01\t")].concat();
    assert_eq!(
        refusal(&text),
        Some(LedgerError::ParameterWidth {
            line: 3,
            span_length: 2,
            observed: 1
        })
    );
}

#[test]
fn ledger_without_its_final_lf_is_refused() {
    let text = [HEADER, ROW_A.trim_end_matches('\n')].concat();
    assert_eq!(refusal(&text), Some(LedgerError::LineTermination));
}
