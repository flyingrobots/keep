//! This module owns reading the pull requests a first-parent range merged,
//! from `git log --first-parent --format=%H%x09%s FROM..TO`.
//!
//! A merge commit subject `Merge pull request #N from ...` names pull request
//! N, and so does a squash subject ending `(#N)`. Any other first-parent
//! commit, such as a direct push, names no pull request, and the release
//! refuses it by name instead of leaving its change out silently.

use std::collections::BTreeSet;

use super::changelog_error::ChangelogError;
use super::release_identity::{CommitId, PullRequestNumber};

const MERGE_PREFIX: &str = "Merge pull request #";

/// One first-parent commit and the pull request it merged.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct FirstParentMerge {
    pub(super) commit: CommitId,
    pub(super) number: PullRequestNumber,
}

/// Reads the listing, one `<commit>\t<subject>` line per commit.
///
/// # Errors
///
/// Refuses an unreadable line, a commit that names no pull request, and a
/// pull request named by two commits.
pub(super) fn merges(listing: &str) -> Result<Vec<FirstParentMerge>, ChangelogError> {
    let mut seen = BTreeSet::new();
    let mut merges = Vec::new();
    for line in listing.lines() {
        let merge = merge(line)?;
        if !seen.insert(merge.number) {
            return Err(ChangelogError::DuplicatePullRequest {
                number: merge.number,
            });
        }
        merges.push(merge);
    }
    Ok(merges)
}

fn merge(line: &str) -> Result<FirstParentMerge, ChangelogError> {
    let unreadable = || ChangelogError::FirstParentListing {
        line: line.to_owned(),
    };
    let (commit, subject) = line.split_once('\t').ok_or_else(unreadable)?;
    let commit = CommitId::parse(commit).ok_or_else(unreadable)?;
    let Some(number) = merge_number(subject).or_else(|| squash_number(subject)) else {
        return Err(ChangelogError::UnattributedCommit {
            commit,
            subject: subject.to_owned(),
        });
    };
    Ok(FirstParentMerge { commit, number })
}

fn merge_number(subject: &str) -> Option<PullRequestNumber> {
    let (number, rest) = subject.strip_prefix(MERGE_PREFIX)?.split_once(' ')?;
    rest.starts_with("from ")
        .then(|| PullRequestNumber::parse(number))
        .flatten()
}

fn squash_number(subject: &str) -> Option<PullRequestNumber> {
    let inside = subject.trim_end().strip_suffix(')')?;
    let (_, number) = inside.rsplit_once("(#")?;
    PullRequestNumber::parse(number)
}

#[cfg(test)]
mod tests {
    use super::super::changelog_error::ChangelogError;
    use super::merges;

    const MERGE: &str = "0776dfab4ccebc1f0454fbfbda1bd7dae4e9545a";
    const SQUASH: &str = "7495d7a0747b51a2d1ae1dc3b3ec2fb7011007f3";

    #[test]
    fn merge_and_squash_subjects_name_their_pull_requests() -> Result<(), ChangelogError> {
        let listing = format!(
            "{MERGE}\tMerge pull request #461 from flyingrobots/task/460\n\
             {SQUASH}\tAdd the large-input lane (#458)\n"
        );
        let numbers: Vec<String> = merges(&listing)?
            .iter()
            .map(|merge| format!("{}={}", merge.number, merge.commit))
            .collect();
        assert_eq!(numbers, [format!("461={MERGE}"), format!("458={SQUASH}")]);
        Ok(())
    }

    #[test]
    fn a_direct_push_is_refused_by_commit() {
        let refused = merges(&format!("{MERGE}\tFix a typo on main\n"));
        assert!(matches!(
            refused,
            Err(ChangelogError::UnattributedCommit { commit, .. }) if commit.as_str() == MERGE
        ));
    }

    #[test]
    fn a_pull_request_merged_twice_is_refused() {
        let listing =
            format!("{MERGE}\tMerge pull request #461 from a/b\n{SQUASH}\tAgain (#461)\n");
        assert!(matches!(
            merges(&listing),
            Err(ChangelogError::DuplicatePullRequest { .. })
        ));
    }

    #[test]
    fn an_empty_range_merges_nothing() -> Result<(), ChangelogError> {
        assert!(merges("")?.is_empty());
        Ok(())
    }

    #[test]
    fn an_unreadable_line_is_refused() {
        assert!(matches!(
            merges("not a listing line\n"),
            Err(ChangelogError::FirstParentListing { .. })
        ));
    }
}
