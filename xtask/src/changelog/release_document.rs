//! This module owns folding a rendered release section into `CHANGELOG.md`.
//!
//! The release heading goes directly under an emptied `## [Unreleased]`
//! heading. The new entries come first, and any text that was under
//! `[Unreleased]` (the entries written before flyingrobots/keep#383) follows
//! them, unchanged, inside the same release.

use super::changelog_error::ChangelogError;
use super::release_identity::ReleaseVersion;

const UNRELEASED_HEADING: &str = "## [Unreleased]";

/// Returns `changelog` with `section` folded under `## [Unreleased]`.
///
/// # Errors
///
/// Refuses a changelog with no `## [Unreleased]` heading, and one that
/// already has a section for `version`.
pub(super) fn fold(
    changelog: &str,
    version: &ReleaseVersion,
    section: &str,
) -> Result<String, ChangelogError> {
    let version_heading = format!("## [{version}]");
    let existing = changelog.lines().any(|line| {
        line.strip_prefix(&version_heading)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
    });
    if existing {
        return Err(ChangelogError::ReleaseAlreadyPresent {
            version: version.clone(),
        });
    }
    let mut document = changelog.to_owned();
    if !document.ends_with('\n') {
        document.push('\n');
    }
    let body_start = body_start(&document).ok_or(ChangelogError::NoUnreleasedHeading)?;
    let (before, after) = document.split_at(body_start);
    let body_end = next_section(after).unwrap_or(after.len());
    let (legacy, tail) = after.split_at(body_end);
    let (release_heading, entries) = section.split_once('\n').unwrap_or((section, ""));
    let parts: Vec<&str> = [
        release_heading,
        entries.trim_matches('\n'),
        legacy.trim_matches('\n'),
    ]
    .into_iter()
    .filter(|part| !part.is_empty())
    .collect();
    let separator = if tail.is_empty() { "" } else { "\n" };
    Ok(format!(
        "{before}\n{}\n{separator}{tail}",
        parts.join("\n\n")
    ))
}

/// Returns the byte offset just after the `## [Unreleased]` heading line.
fn body_start(document: &str) -> Option<usize> {
    let mut offset = 0_usize;
    for line in document.split_inclusive('\n') {
        offset = offset.checked_add(line.len())?;
        if line.trim_end() == UNRELEASED_HEADING {
            return Some(offset);
        }
    }
    None
}

/// Returns the offset of the next `## ` heading line in `text`.
fn next_section(text: &str) -> Option<usize> {
    let mut offset = 0_usize;
    for line in text.split_inclusive('\n') {
        if line.starts_with("## ") {
            return Some(offset);
        }
        offset = offset.checked_add(line.len())?;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::super::changelog_error::ChangelogError;
    use super::super::release_identity::ReleaseVersion;
    use super::fold;

    const CHANGELOG: &str = "# Changelog\n\nIntro.\n\n## [Unreleased]\n\n- Legacy entry (#300).\n\n## [0.0.1] - 2026-01-01\n\n- Old.\n";

    fn version(text: &str) -> Result<ReleaseVersion, ChangelogError> {
        ReleaseVersion::parse(text).ok_or(ChangelogError::Usage("test"))
    }

    #[test]
    fn a_release_folds_new_entries_above_the_legacy_unreleased_text() -> Result<(), ChangelogError>
    {
        let folded = fold(
            CHANGELOG,
            &version("0.1.0")?,
            "## [0.1.0] - 2026-12-16\n\n- (#384) New.\n",
        )?;
        assert_eq!(
            folded,
            "# Changelog\n\nIntro.\n\n## [Unreleased]\n\n## [0.1.0] - 2026-12-16\n\n- (#384) New.\n\n- Legacy entry (#300).\n\n## [0.0.1] - 2026-01-01\n\n- Old.\n"
        );
        Ok(())
    }

    #[test]
    fn a_release_with_no_entries_still_gets_its_heading() -> Result<(), ChangelogError> {
        let folded = fold(
            "# Changelog\n\n## [Unreleased]\n",
            &version("0.1.0")?,
            "## [0.1.0] - 2026-12-16\n",
        )?;
        assert_eq!(
            folded,
            "# Changelog\n\n## [Unreleased]\n\n## [0.1.0] - 2026-12-16\n"
        );
        Ok(())
    }

    #[test]
    fn a_changelog_without_an_unreleased_heading_is_refused() -> Result<(), ChangelogError> {
        let refused = fold(
            "# Changelog\n",
            &version("0.1.0")?,
            "## [0.1.0] - 2026-12-16\n",
        );
        assert!(matches!(refused, Err(ChangelogError::NoUnreleasedHeading)));
        Ok(())
    }

    #[test]
    fn a_version_released_before_is_refused() -> Result<(), ChangelogError> {
        let refused = fold(CHANGELOG, &version("0.0.1")?, "## [0.0.1] - 2026-12-16\n");
        assert!(matches!(
            refused,
            Err(ChangelogError::ReleaseAlreadyPresent { .. })
        ));
        Ok(())
    }
}
