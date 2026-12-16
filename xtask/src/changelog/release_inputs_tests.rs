use super::super::changelog_error::ChangelogError;
use super::super::gh_pull_request::admit;
use super::super::release_fixture::{
    RELEASE_GOLDEN, answer, fixture_error, inputs, recorded_changes, recorded_merge,
};
use super::super::section::MalformedSection;

/// Every ordering of `items`, by Heap's algorithm.
fn permutations<Item: Clone>(items: &[Item]) -> Vec<Vec<Item>> {
    let mut current = items.to_vec();
    let mut counters = vec![0_usize; current.len()];
    let mut orderings = vec![current.clone()];
    let mut index = 1;
    while index < current.len() {
        let counter = counters.get(index).copied().unwrap_or(index);
        if counter < index {
            let other = if index % 2 == 0 { 0 } else { counter };
            current.swap(other, index);
            orderings.push(current.clone());
            if let Some(slot) = counters.get_mut(index) {
                *slot = counter.saturating_add(1);
            }
            index = 1;
        } else {
            if let Some(slot) = counters.get_mut(index) {
                *slot = 0;
            }
            index = index.saturating_add(1);
        }
    }
    orderings
}

#[test]
fn recorded_gh_answers_render_the_golden_section_in_every_order() -> Result<(), ChangelogError> {
    let changes = recorded_changes()?;
    let orderings = permutations(&changes);
    assert_eq!(orderings.len(), 720);
    for ordering in orderings {
        assert_eq!(inputs(ordering)?.render()?, RELEASE_GOLDEN);
    }
    Ok(())
}

#[test]
fn the_newest_merge_comes_first_and_the_higher_number_breaks_ties() -> Result<(), ChangelogError> {
    let order: Vec<String> = inputs(recorded_changes()?)?
        .changes()
        .iter()
        .map(|change| change.number.to_string())
        .collect();
    assert_eq!(order, ["504", "505", "503", "502", "501", "506"]);
    Ok(())
}

#[test]
fn a_range_with_no_pull_requests_renders_only_the_heading() -> Result<(), ChangelogError> {
    assert_eq!(inputs(Vec::new())?.render()?, "## [0.1.0] - 2026-12-16\n");
    Ok(())
}

#[test]
fn a_malformed_section_refuses_the_release_by_pull_request() -> Result<(), ChangelogError> {
    let merge = recorded_merge("502")?;
    let broken = answer(&merge)?.replace("```\\n\\n## Tests", "\\n\\n## Tests");
    let mut changes = recorded_changes()?;
    changes.retain(|change| change.number != merge.number);
    changes.push(admit(&merge, &broken)?);
    let refused = inputs(changes)?.render();
    assert!(matches!(
        refused,
        Err(ChangelogError::MalformedSection {
            number,
            reason: MalformedSection::UnclosedFence
        }) if number == merge.number
    ));
    Ok(())
}

#[test]
fn one_pull_request_twice_is_refused() -> Result<(), ChangelogError> {
    let mut changes = recorded_changes()?;
    let first = changes
        .first()
        .cloned()
        .ok_or_else(|| fixture_error("change"))?;
    changes.push(first);
    assert!(matches!(
        inputs(changes),
        Err(ChangelogError::DuplicatePullRequest { .. })
    ));
    Ok(())
}

#[test]
fn a_gh_answer_for_another_merge_commit_is_refused() -> Result<(), ChangelogError> {
    let merge = recorded_merge("504")?;
    let moved = answer(&merge)?.replace(&"4".repeat(40), &"7".repeat(40));
    assert!(matches!(
        admit(&merge, &moved),
        Err(ChangelogError::MergeCommitMismatch { .. })
    ));
    Ok(())
}

#[test]
fn a_gh_answer_that_is_unmerged_duplicated_or_extended_is_refused() -> Result<(), ChangelogError> {
    let merge = recorded_merge("504")?;
    let recorded = answer(&merge)?;
    for changed in [
        recorded.replace("\"mergedAt\":\"2026-12-12T00:00:00Z\"", "\"mergedAt\":null"),
        recorded.replace("\"number\":504}", "\"number\":504,\"number\":504}"),
        recorded.replace("\"number\":504}", "\"number\":504,\"title\":\"x\"}"),
        recorded.replace("\"number\":504}", "\"number\":505}"),
        recorded.replace("\"body\":null", "\"body\":7"),
    ] {
        assert!(
            matches!(
                admit(&merge, &changed),
                Err(ChangelogError::PullRequestResponse { .. })
            ),
            "{changed}"
        );
    }
    Ok(())
}
