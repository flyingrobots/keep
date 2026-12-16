//! This module owns the identifiers a release is built from: pull request
//! numbers, Git commit names and release version labels.

use std::fmt;

const VERSION_MAXIMUM_BYTES: usize = 64;

/// A GitHub pull request number: a positive decimal without leading zeros.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(crate) struct PullRequestNumber(u32);

/// A full Git object name: 40 (SHA-1) or 64 (SHA-256) lowercase hex digits.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct CommitId(String);

/// A release version label: it starts with a digit and holds only ASCII
/// letters, digits, `.`, `-` and `+`, so it is safe in a file name.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ReleaseVersion(String);

impl PullRequestNumber {
    /// Admits a canonical positive decimal.
    pub(super) fn parse(text: &str) -> Option<Self> {
        let canonical = !text.is_empty()
            && !text.starts_with('0')
            && text.bytes().all(|byte| byte.is_ascii_digit());
        if !canonical {
            return None;
        }
        text.parse().ok().map(Self)
    }

    pub(super) fn from_u64(value: u64) -> Option<Self> {
        u32::try_from(value)
            .ok()
            .filter(|value| *value > 0)
            .map(Self)
    }
}

impl CommitId {
    pub(super) fn parse(text: &str) -> Option<Self> {
        let lowercase_hex = text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
        (lowercase_hex && matches!(text.len(), 40 | 64)).then(|| Self(text.to_owned()))
    }

    pub(super) fn as_str(&self) -> &str {
        &self.0
    }
}

impl ReleaseVersion {
    pub(super) fn parse(text: &str) -> Option<Self> {
        let admitted = text.len() <= VERSION_MAXIMUM_BYTES
            && text.starts_with(|first: char| first.is_ascii_digit())
            && text
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'+'));
        admitted.then(|| Self(text.to_owned()))
    }
}

impl fmt::Display for PullRequestNumber {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

impl fmt::Display for CommitId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl fmt::Display for ReleaseVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::{CommitId, PullRequestNumber, ReleaseVersion};

    #[test]
    fn only_canonical_positive_decimals_are_pull_request_numbers() {
        assert_eq!(
            PullRequestNumber::parse("384").map(|number| number.to_string()),
            Some(String::from("384"))
        );
        for text in ["", "0", "0384", "+384", "38 4", "4294967296"] {
            assert_eq!(PullRequestNumber::parse(text), None, "{text}");
        }
    }

    #[test]
    fn only_full_lowercase_object_names_are_commits() {
        assert!(CommitId::parse(&"a".repeat(40)).is_some());
        assert!(CommitId::parse(&"0".repeat(64)).is_some());
        for text in [
            "A".repeat(40),
            "a".repeat(39),
            "a".repeat(41),
            "g".repeat(40),
        ] {
            assert_eq!(CommitId::parse(&text), None, "{text}");
        }
    }

    #[test]
    fn a_version_is_refused_when_it_could_escape_a_file_name() {
        assert!(ReleaseVersion::parse("0.1.0-rc.1+build.7").is_some());
        for text in [
            "",
            "v0.1.0",
            "0.1.0/..",
            "0.1 .0",
            "../0.1.0",
            &"1".repeat(65),
        ] {
            assert_eq!(ReleaseVersion::parse(text), None, "{text}");
        }
    }
}
