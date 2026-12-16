//! This module owns the `## Changelog` section grammar: where the section is
//! in a pull request description, and what kind of entry its text is.
//!
//! The section starts at a level-2 `Changelog` heading outside fenced code and
//! runs to the next level-1 or level-2 heading outside fenced code, or to the
//! end of the description. HTML comments are removed first, line ends are
//! normalized to LF, trailing whitespace is removed from every line, runs of
//! blank lines collapse to one, and leading and trailing blank lines go. The
//! text that remains is the section text: it is what a release records and
//! renders, and nothing else of the description is ever read.

use super::markdown_line::{
    ends_section, is_any_heading, is_changelog_heading, list_item, scan_fences,
};

const NONE_PREFIX: &str = "none:";

/// The normalized text of a description's `## Changelog` section.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct SectionText(String);

/// What a section's text contributes to a release.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum SectionKind {
    /// The description has no `## Changelog` heading.
    Missing,
    /// The section holds nothing but whitespace and comments.
    Empty,
    /// The section is a `none: <reason>` statement: no entry.
    NoEntry,
    /// The section is a changelog entry.
    Entry,
    /// The section cannot be read as either an entry or `none:`.
    Malformed(MalformedSection),
}

/// Why a section is neither an entry nor a `none:` statement.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum MalformedSection {
    UnclosedFence,
    UnterminatedComment,
    NestedHeading,
    EntriesAfterNone,
}

impl SectionText {
    /// Wraps text recorded by an earlier release; it is classified as written.
    pub(super) const fn recorded(text: String) -> Self {
        Self(text)
    }

    pub(super) fn as_str(&self) -> &str {
        &self.0
    }

    pub(super) fn kind(&self) -> SectionKind {
        classify(&self.0)
    }
}

/// Returns the section text of a description, or `None` when it has no
/// `## Changelog` heading.
pub(super) fn extract(body: &str) -> Option<SectionText> {
    let uncommented = without_comments(&body.replace("\r\n", "\n"));
    let lines: Vec<&str> = uncommented.split('\n').collect();
    let outside = scan_fences(&lines).outside;
    let is_outside = |index: &usize| outside.get(*index).copied().unwrap_or(false);
    let start = (0..lines.len()).filter(is_outside).find(|index| {
        lines
            .get(*index)
            .is_some_and(|line| is_changelog_heading(line))
    })?;
    let first = start.checked_add(1)?;
    let end = (first..lines.len())
        .filter(is_outside)
        .find(|index| lines.get(*index).is_some_and(|line| ends_section(line)))
        .unwrap_or(lines.len());
    Some(SectionText(normalized(lines.get(first..end)?)))
}

/// Returns the section kind of a description, `Missing` included.
pub(super) fn section_kind(body: &str) -> SectionKind {
    extract(body).map_or(SectionKind::Missing, |text| text.kind())
}

fn classify(text: &str) -> SectionKind {
    if text.trim().is_empty() {
        return SectionKind::Empty;
    }
    let lines: Vec<&str> = text.split('\n').collect();
    let fences = scan_fences(&lines);
    if fences.open_at_end {
        return SectionKind::Malformed(MalformedSection::UnclosedFence);
    }
    if text.contains("<!--") {
        return SectionKind::Malformed(MalformedSection::UnterminatedComment);
    }
    let nested = lines
        .iter()
        .zip(&fences.outside)
        .any(|(line, outside)| *outside && is_any_heading(line));
    if nested {
        return SectionKind::Malformed(MalformedSection::NestedHeading);
    }
    none_statement(text.trim()).unwrap_or(SectionKind::Entry)
}

fn none_statement(text: &str) -> Option<SectionKind> {
    let prefix = text.get(..NONE_PREFIX.len())?;
    if !prefix.eq_ignore_ascii_case(NONE_PREFIX) {
        return None;
    }
    let reason = text.get(NONE_PREFIX.len()..)?.trim();
    if reason.contains("\n\n") || reason.split('\n').any(|line| list_item(line).is_some()) {
        return Some(SectionKind::Malformed(MalformedSection::EntriesAfterNone));
    }
    Some(if reason.is_empty() {
        SectionKind::Empty
    } else {
        SectionKind::NoEntry
    })
}

/// Removes every terminated `<!-- ... -->` comment; an unterminated opener and
/// everything after it are kept, so `classify` can refuse it.
fn without_comments(text: &str) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after_open)) = rest.split_once("<!--") {
        let Some((_, after_close)) = after_open.split_once("-->") else {
            break;
        };
        kept.push_str(before);
        rest = after_close;
    }
    kept.push_str(rest);
    kept
}

fn normalized(lines: &[&str]) -> String {
    let mut text = String::new();
    let mut blank_run = false;
    for line in lines.iter().map(|line| line.trim_end()) {
        if line.is_empty() {
            blank_run = !text.is_empty();
            continue;
        }
        if blank_run {
            text.push('\n');
            blank_run = false;
        }
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(line);
    }
    text
}

#[cfg(test)]
#[path = "section_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "section_property_tests.rs"]
mod property_tests;
