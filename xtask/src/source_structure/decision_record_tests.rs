//! This module owns the laws for decision records as the exception laws
//! read them.
//!
//! Oracle: the rule is stated in `rationale.md` beside this file: a record
//! names a scope when one line of its text holds the file path in backticks
//! and the item name in backticks. Each expected value is written by hand.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use super::super::architectural_exception::ExceptionScope;
use super::super::source_error::SourceStructureError;
use super::super::source_inventory::select;
use super::{
    DecisionRecordError, DecisionRecords, ScopeMention, as_record_refusal, numbered_records,
    record_text,
};
use crate::git_inventory::GitPath;

const RECORD: &str = "docs/adr/0004-hexagonal-boundary-architecture.md";

const SCOPE: ExceptionScope = ExceptionScope {
    file: "src/store/port.rs",
    name: "RangeReadError",
};

fn one_record(text: &str) -> DecisionRecords {
    DecisionRecords::from_texts(BTreeMap::from([(RECORD.to_owned(), text.to_owned())]))
}

#[test]
fn a_record_that_holds_the_file_and_the_name_in_backticks_names_the_scope() {
    let records = one_record("`src/store/port.rs` may name `RangeReadError` until #236.\n");
    assert_eq!(records.mention(RECORD, SCOPE), ScopeMention::Named);
}

#[test]
fn a_record_that_holds_neither_the_file_nor_the_name_omits_the_file() {
    let records = one_record("Keep separates identity from physical storage.\n");
    assert_eq!(records.mention(RECORD, SCOPE), ScopeMention::FileOmitted);
}

#[test]
fn a_record_that_holds_the_file_and_not_the_name_omits_the_name() {
    let records = one_record("`src/store/port.rs` may name `ReconstructionError`.\n");
    assert_eq!(records.mention(RECORD, SCOPE), ScopeMention::NameOmitted);
}

#[test]
fn a_file_path_written_outside_backticks_does_not_name_the_file() {
    let records = one_record("src/store/port.rs may name `RangeReadError`.\n");
    assert_eq!(records.mention(RECORD, SCOPE), ScopeMention::FileOmitted);
}

#[test]
fn a_longer_identifier_that_contains_the_name_does_not_name_it() {
    let records = one_record("`src/store/port.rs` may name `PortRangeReadError`.\n");
    assert_eq!(records.mention(RECORD, SCOPE), ScopeMention::NameOmitted);
}

#[test]
fn a_path_no_record_was_read_for_is_a_missing_record() {
    let records = one_record("`src/store/port.rs` may name `RangeReadError`.\n");
    assert_eq!(
        records.mention("docs/adr/0099-not-written.md", SCOPE),
        ScopeMention::RecordMissing
    );
}

/// Oracle: of the four inventoried paths, only the first is a numbered
/// record directly in `docs/adr`. The directory's index, a record under a
/// subdirectory and a page elsewhere must not be read as records.
#[test]
fn only_numbered_records_in_the_decision_record_directory_are_selected() {
    let inventoried = [
        RECORD,
        "docs/adr/README.md",
        "docs/adr/drafts/0099-unreviewed.md",
        "docs/architecture/0004-hexagonal-boundary-architecture.md",
    ];
    let present = inventoried
        .iter()
        .map(|path| GitPath::new(path.as_bytes().to_vec()))
        .collect();
    let inventory = select(&present, &BTreeSet::new());
    assert_eq!(
        inventory
            .map(|inventory| {
                numbered_records(&inventory.executable_candidates)
                    .map(|(path, _)| path.to_owned())
                    .collect::<Vec<String>>()
            })
            .map_err(|error| error.to_string()),
        Ok(vec![RECORD.to_owned()])
    );
}

#[test]
fn record_bytes_that_are_not_utf8_are_refused() {
    assert_eq!(
        record_text(RECORD, vec![0xff, 0xfe]),
        Err(DecisionRecordError::Encoding {
            path: RECORD.to_owned(),
        })
    );
}

#[test]
fn record_bytes_one_past_the_bound_are_refused() {
    let bytes = vec![b'a'; (1 << 20) + 1];
    assert_eq!(
        record_text(RECORD, bytes),
        Err(DecisionRecordError::TooLarge {
            path: RECORD.to_owned(),
            maximum: 1 << 20,
        })
    );
}

#[test]
fn record_bytes_at_the_bound_are_admitted_as_text() {
    let bytes = vec![b'a'; 1 << 20];
    assert_eq!(
        record_text(RECORD, bytes).map(|text| text.len()),
        Ok(1 << 20)
    );
}

#[test]
fn the_unreadable_record_diagnostics_name_the_record() {
    let encoding = DecisionRecordError::Encoding {
        path: RECORD.to_owned(),
    };
    assert_eq!(
        encoding.to_string(),
        "decision record `docs/adr/0004-hexagonal-boundary-architecture.md` is not UTF-8"
    );
}

/// The reviewer's cross-pairing: the record grants (`limits.rs`,
/// `RangeReadError`) and (`reads.rs`, `ReconstructionError`). Neither line
/// grants `RangeReadError` to `reads.rs`.
#[test]
fn a_file_from_one_line_and_a_name_from_another_are_not_a_named_scope() {
    let records = one_record(
        "- `src/store/limits.rs` may name `RangeReadError`.\n\
         - `src/store/reads.rs` may name `ReconstructionError`.\n",
    );
    let crossed = ExceptionScope {
        file: "src/store/reads.rs",
        name: "RangeReadError",
    };
    assert_eq!(records.mention(RECORD, crossed), ScopeMention::Split);
}

#[test]
fn a_file_and_a_name_on_one_line_among_other_lines_name_the_scope() {
    let records = one_record(
        "- `src/store/limits.rs` may name `ReconstructionError`.\n\
         - `src/store/port.rs` may name `RangeReadError`.\n",
    );
    assert_eq!(records.mention(RECORD, SCOPE), ScopeMention::Named);
}

#[test]
fn a_file_and_a_name_wrapped_onto_two_lines_do_not_name_the_scope() {
    let records = one_record("The port in `src/store/port.rs` may name\n`RangeReadError`.\n");
    assert_eq!(records.mention(RECORD, SCOPE), ScopeMention::Split);
}

/// Oracle: the refusal the source check gives any non-regular path, which
/// calls it a source module, must be renamed for a decision record.
#[test]
fn a_decision_record_that_is_not_a_regular_file_is_refused_as_a_decision_record() {
    let refusal = SourceStructureError::NonRegular(PathBuf::from(RECORD));
    assert_eq!(
        as_record_refusal(RECORD, refusal).to_string(),
        "decision record `docs/adr/0004-hexagonal-boundary-architecture.md` \
         is not a regular file"
    );
}

#[test]
fn a_failure_to_open_a_record_that_is_not_about_its_kind_is_passed_through() {
    let refusal = SourceStructureError::SourceFileChanged(PathBuf::from(RECORD));
    assert_eq!(
        as_record_refusal(RECORD, refusal).to_string(),
        "repository source changed during inspection: \
         `docs/adr/0004-hexagonal-boundary-architecture.md`"
    );
}
