//! This module owns how one pull request's section text becomes release
//! lines: each top-level item, or the first paragraph, opens with `(#N)`, and
//! the text itself is copied as written.

use super::markdown_line::{list_item, opens_fence, scan_fences};
use super::release_identity::PullRequestNumber;

/// Renders one entry's lines. The text is the contributor's, unchanged except
/// for the `(#N)` reference and the indentation that keeps later paragraphs
/// inside the first item.
pub(super) fn entry_lines(number: PullRequestNumber, text: &str) -> Vec<String> {
    let reference = format!("(#{number})");
    let mut lines = Vec::new();
    for block in blocks(text) {
        if block
            .first()
            .is_some_and(|first| list_item(first).is_some())
        {
            push_list(&mut lines, &reference, &block);
        } else if !lines.is_empty() {
            lines.push(String::new());
            lines.extend(indented(&block));
        } else if block.first().is_some_and(|first| opens_fence(first)) {
            lines.push(format!("- {reference}"));
            lines.push(String::new());
            lines.extend(indented(&block));
        } else if let Some((first, rest)) = block.split_first() {
            lines.push(format!("- {reference} {first}"));
            lines.extend(indented(rest));
        }
    }
    lines
}

fn push_list(lines: &mut Vec<String>, reference: &str, block: &[&str]) {
    let outside = scan_fences(block).outside;
    for (line, outside) in block.iter().zip(outside) {
        match list_item(line).filter(|_| outside) {
            Some((marker, item)) => lines.push(format!("{marker}{reference} {item}")),
            None => lines.push((*line).to_owned()),
        }
    }
}

/// Splits text on blank lines outside fenced code; a fence is never split.
fn blocks(text: &str) -> Vec<Vec<&str>> {
    let lines: Vec<&str> = text.split('\n').collect();
    let outside = scan_fences(&lines).outside;
    let mut blocks = vec![Vec::new()];
    for (line, outside) in lines.into_iter().zip(outside) {
        if outside && line.trim().is_empty() {
            blocks.push(Vec::new());
        } else if let Some(current) = blocks.last_mut() {
            current.push(line);
        }
    }
    blocks.retain(|block| !block.is_empty());
    blocks
}

fn indented(lines: &[&str]) -> Vec<String> {
    lines
        .iter()
        .map(|line| {
            if line.is_empty() {
                String::new()
            } else {
                format!("  {line}")
            }
        })
        .collect()
}
