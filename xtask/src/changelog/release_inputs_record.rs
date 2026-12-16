//! This module owns the committed release-inputs record format,
//! `keep.changelog.release-inputs/v1`, and its strict decoder.
//!
//! The record is LF-terminated UTF-8 text with one canonical spelling:
//!
//! ```text
//! keep.changelog.release-inputs/v1
//! version <version>
//! date <YYYY-MM-DD>
//! from <commit>
//! to <commit>
//! pull-requests <count>
//! ```
//!
//! followed by `count` pull request blocks, newest merge first and the higher
//! number first between equal merge times:
//!
//! ```text
//! pr <number>
//! merge-commit <commit>
//! merged-at <YYYY-MM-DDTHH:MM:SSZ>
//! section-sha256 <64 lowercase hex digits>
//! section-bytes <length>
//! <exactly length bytes of section text>
//! end
//! ```
//!
//! The section text is stored verbatim, length-prefixed, so it needs no
//! escaping; one LF follows it before `end`. Numbers are canonical decimals.
//! The decoder refuses an unknown header, a missing, reordered or unknown
//! field, a digest that does not match its text, a duplicate pull request or
//! merge commit, out-of-order blocks, trailing bytes, and any record whose
//! re-encoding is not byte-identical to it.

use std::fmt::Write as _;

use super::changelog_error::{ChangelogError, RecordProblem};
use super::release_identity::{CommitId, PullRequestNumber, ReleaseVersion};
use super::release_inputs::{ReleaseChange, ReleaseInputs, ReleaseRange};
use super::section::SectionText;
use super::section_digest::sha256_hex;
use super::utc_instant::{ReleaseDate, UtcInstant};

const HEADER: &str = "keep.changelog.release-inputs/v1";
/// The largest record the decoder reads.
pub(super) const RECORD_MAXIMUM_BYTES: usize = 16_777_216;
/// The largest section text a record holds; a GitHub description is at most
/// 65,536 characters of up to four bytes each.
const SECTION_MAXIMUM_BYTES: usize = 262_144;

/// Encodes inputs in the record's one canonical spelling.
pub(super) fn encode(inputs: &ReleaseInputs) -> Result<String, ChangelogError> {
    let range = inputs.range();
    let mut record = format!(
        "{HEADER}\nversion {}\ndate {}\nfrom {}\nto {}\npull-requests {}\n",
        inputs.version(),
        inputs.date(),
        range.from,
        range.to,
        inputs.changes().len()
    );
    let too_long = || refusal(0, RecordProblem::SectionTooLong);
    for change in inputs.changes() {
        let text = change.section.as_str();
        let digest = sha256_hex(text.as_bytes()).ok_or_else(too_long)?;
        write!(
            record,
            "pr {}\nmerge-commit {}\nmerged-at {}\nsection-sha256 {digest}\nsection-bytes {}\n{text}\nend\n",
            change.number,
            change.merge_commit,
            change.merged_at,
            text.len()
        )
        .map_err(|_| too_long())?;
    }
    Ok(record)
}

/// Decodes a record, admitting only its canonical spelling.
///
/// # Errors
///
/// Returns a typed record refusal naming the line and the expectation.
pub(super) fn decode(bytes: &[u8]) -> Result<ReleaseInputs, ChangelogError> {
    if bytes.len() > RECORD_MAXIMUM_BYTES {
        return Err(refusal(0, RecordProblem::TooLarge));
    }
    let mut cursor = Cursor {
        rest: bytes,
        line: 0,
    };
    cursor.expect_line(HEADER)?;
    let version = cursor.field("version", ReleaseVersion::parse)?;
    let date = cursor.field("date", ReleaseDate::parse)?;
    let from = cursor.field("from", CommitId::parse)?;
    let to = cursor.field("to", CommitId::parse)?;
    let count = cursor.field("pull-requests", canonical_usize)?;
    let mut changes = Vec::new();
    for _ in 0..count {
        changes.push(decode_change(&mut cursor)?);
    }
    if !cursor.rest.is_empty() {
        return Err(refusal(cursor.line, RecordProblem::TrailingBytes));
    }
    let inputs = ReleaseInputs::new(version, date, ReleaseRange { from, to }, changes)?;
    if encode(&inputs)?.as_bytes() != bytes {
        return Err(refusal(0, RecordProblem::Noncanonical));
    }
    Ok(inputs)
}

fn decode_change(cursor: &mut Cursor<'_>) -> Result<ReleaseChange, ChangelogError> {
    let number = cursor.field("pr", PullRequestNumber::parse)?;
    let merge_commit = cursor.field("merge-commit", CommitId::parse)?;
    let merged_at = cursor.field("merged-at", UtcInstant::parse)?;
    let recorded = cursor.field("section-sha256", |text| Some(text.to_owned()))?;
    let length = cursor.field("section-bytes", canonical_usize)?;
    if length > SECTION_MAXIMUM_BYTES {
        return Err(refusal(cursor.line, RecordProblem::SectionTooLong));
    }
    let text = cursor.section(length)?;
    cursor.expect_line("end")?;
    let computed = sha256_hex(text.as_bytes())
        .ok_or_else(|| refusal(cursor.line, RecordProblem::SectionTooLong))?;
    if computed != recorded {
        return Err(ChangelogError::SectionDigestMismatch {
            number,
            recorded,
            computed,
        });
    }
    Ok(ReleaseChange {
        number,
        merge_commit,
        merged_at,
        section: SectionText::recorded(text),
    })
}

struct Cursor<'record> {
    rest: &'record [u8],
    line: usize,
}

impl Cursor<'_> {
    fn next_line(&mut self) -> Result<&str, ChangelogError> {
        self.line = self
            .line
            .checked_add(1)
            .ok_or_else(|| refusal(0, RecordProblem::TooLarge))?;
        let line = self.line;
        let end = self
            .rest
            .iter()
            .position(|byte| *byte == b'\n')
            .ok_or_else(|| refusal(line, RecordProblem::Truncated))?;
        let (text, rest) = self.rest.split_at(end);
        self.rest = rest.get(1..).unwrap_or_default();
        std::str::from_utf8(text).map_err(|_| refusal(line, RecordProblem::Encoding))
    }

    fn expect_line(&mut self, expected: &'static str) -> Result<(), ChangelogError> {
        let line = self.next_line()?;
        if line == expected {
            return Ok(());
        }
        Err(refusal(self.line, RecordProblem::Expected(expected)))
    }

    fn field<Value>(
        &mut self,
        key: &'static str,
        admit: impl FnOnce(&str) -> Option<Value>,
    ) -> Result<Value, ChangelogError> {
        let line = self.next_line()?;
        line.strip_prefix(key)
            .and_then(|rest| rest.strip_prefix(' '))
            .and_then(admit)
            .ok_or_else(|| refusal(self.line, RecordProblem::Expected(key)))
    }

    fn section(&mut self, length: usize) -> Result<String, ChangelogError> {
        let line = self.line;
        let text = self
            .rest
            .get(..length)
            .ok_or_else(|| refusal(line, RecordProblem::Truncated))?;
        let after = self
            .rest
            .get(length..)
            .and_then(|after| after.strip_prefix(b"\n"))
            .ok_or_else(|| refusal(line, RecordProblem::Expected("LF after the section text")))?;
        let text =
            String::from_utf8(text.to_vec()).map_err(|_| refusal(line, RecordProblem::Encoding))?;
        let newlines = text.bytes().filter(|byte| *byte == b'\n').count();
        self.line = line
            .checked_add(newlines)
            .and_then(|line| line.checked_add(1))
            .ok_or_else(|| refusal(line, RecordProblem::TooLarge))?;
        self.rest = after;
        Ok(text)
    }
}

fn canonical_usize(text: &str) -> Option<usize> {
    let canonical = text == "0"
        || (!text.starts_with('0')
            && !text.is_empty()
            && text.bytes().all(|byte| byte.is_ascii_digit()));
    canonical.then(|| text.parse().ok()).flatten()
}

const fn refusal(line: usize, problem: RecordProblem) -> ChangelogError {
    ChangelogError::Record { line, problem }
}

#[cfg(test)]
#[path = "release_inputs_record_tests.rs"]
mod tests;
