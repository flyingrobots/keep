use super::super::changelog_error::{ChangelogError, RecordProblem};
use super::super::release_fixture::{RECORD_GOLDEN, RELEASE_GOLDEN, inputs, recorded_changes};
use super::{decode, encode};

const DIGEST_505: &str =
    "section-sha256 a99fee5a8ba05528bb1b426b3c3f2c6455373f9055c5c962d136ca4dee24843f";

fn record_problem(record: &str) -> Option<RecordProblem> {
    match decode(record.as_bytes()) {
        Err(ChangelogError::Record { problem, .. }) => Some(problem),
        _ => None,
    }
}

#[test]
fn recorded_inputs_encode_to_the_golden_record() -> Result<(), ChangelogError> {
    assert_eq!(encode(&inputs(recorded_changes()?)?)?, RECORD_GOLDEN);
    Ok(())
}

#[test]
fn the_golden_record_re_renders_the_golden_section_byte_for_byte() -> Result<(), ChangelogError> {
    let replayed = decode(RECORD_GOLDEN.as_bytes())?;
    assert_eq!(replayed.render()?, RELEASE_GOLDEN);
    assert_eq!(replayed, inputs(recorded_changes()?)?);
    Ok(())
}

#[test]
fn an_edited_section_text_is_refused_by_its_digest() {
    let edited = RECORD_GOLDEN.replacen("Measure the transfer", "Measure  the transfe", 1);
    assert!(matches!(
        decode(edited.as_bytes()),
        Err(ChangelogError::SectionDigestMismatch { number, .. }) if number.to_string() == "505"
    ));
}

#[test]
fn reordered_blocks_are_noncanonical() -> Result<(), ChangelogError> {
    let (head, blocks) = RECORD_GOLDEN
        .split_once("pr 504\n")
        .ok_or(ChangelogError::Usage("record head"))?;
    let (first, rest) = blocks
        .split_once("pr 505\n")
        .ok_or(ChangelogError::Usage("record blocks"))?;
    let swapped = format!("{head}pr 505\n{rest}pr 504\n{first}");
    assert_eq!(record_problem(&swapped), Some(RecordProblem::Noncanonical));
    Ok(())
}

#[test]
fn a_duplicated_block_is_refused() -> Result<(), ChangelogError> {
    let (_, last) = RECORD_GOLDEN
        .rsplit_once("pr 506\n")
        .ok_or(ChangelogError::Usage("record tail"))?;
    let duplicated =
        format!("{RECORD_GOLDEN}pr 506\n{last}").replacen("pull-requests 6", "pull-requests 7", 1);
    assert!(matches!(
        decode(duplicated.as_bytes()),
        Err(ChangelogError::DuplicatePullRequest { .. })
    ));
    Ok(())
}

#[test]
fn malformed_records_are_refused_with_their_problem() {
    for (record, problem) in [
        (
            RECORD_GOLDEN.replacen("/v1", "/v2", 1),
            RecordProblem::Expected("keep.changelog.release-inputs/v1"),
        ),
        (format!("{RECORD_GOLDEN}\n"), RecordProblem::TrailingBytes),
        (
            RECORD_GOLDEN.replacen("pull-requests 6", "pull-requests 06", 1),
            RecordProblem::Expected("pull-requests"),
        ),
        (
            RECORD_GOLDEN.replacen("merged-at 2026-12-12T00:00:00Z", "merged-at 2026-12-12", 1),
            RecordProblem::Expected("merged-at"),
        ),
        (
            RECORD_GOLDEN.replacen("from aaaa", "from AAAA", 1),
            RecordProblem::Expected("from"),
        ),
        (
            RECORD_GOLDEN.replacen("version 0.1.0", "release 0.1.0", 1),
            RecordProblem::Expected("version"),
        ),
        (
            RECORD_GOLDEN
                .get(..RECORD_GOLDEN.len().saturating_sub(4))
                .unwrap_or_default()
                .to_owned(),
            RecordProblem::Truncated,
        ),
    ] {
        assert_eq!(record_problem(&record), Some(problem), "{record}");
    }
}

#[test]
fn a_section_length_past_its_text_is_refused() {
    let lengthened = RECORD_GOLDEN.replacen(
        &format!("{DIGEST_505}\nsection-bytes 81\n"),
        &format!("{DIGEST_505}\nsection-bytes 82\n"),
        1,
    );
    assert_ne!(lengthened, RECORD_GOLDEN);
    assert_eq!(
        record_problem(&lengthened),
        Some(RecordProblem::Expected("LF after the section text"))
    );
}

#[test]
fn a_record_past_its_bound_is_refused_before_it_is_read() {
    let oversized = vec![b'x'; super::RECORD_MAXIMUM_BYTES.saturating_add(1)];
    assert!(matches!(
        decode(&oversized),
        Err(ChangelogError::Record {
            problem: RecordProblem::TooLarge,
            ..
        })
    ));
}
