//! This module owns the line-level Markdown recognition the changelog grammar
//! needs: `CommonMark` code fences, ATX headings and list-item markers.

/// Each line's position relative to fenced code. Fence lines count as inside.
pub(super) struct FenceScan {
    pub(super) outside: Vec<bool>,
    pub(super) open_at_end: bool,
}

#[derive(Clone, Copy)]
struct Fence {
    marker: char,
    length: usize,
}

pub(super) fn scan_fences(lines: &[&str]) -> FenceScan {
    let mut outside = Vec::with_capacity(lines.len());
    let mut open: Option<Fence> = None;
    for line in lines {
        if let Some(fence) = open {
            outside.push(false);
            if fence.closes(line) {
                open = None;
            }
        } else {
            open = Fence::opening(line);
            outside.push(open.is_none());
        }
    }
    FenceScan {
        outside,
        open_at_end: open.is_some(),
    }
}

/// Whether a line opens a code fence: up to three spaces, then three or more
/// backticks or tildes.
pub(super) fn opens_fence(line: &str) -> bool {
    Fence::opening(line).is_some()
}

impl Fence {
    fn opening(line: &str) -> Option<Self> {
        let rest = without_indent(line)?;
        let marker = rest
            .chars()
            .next()
            .filter(|first| matches!(first, '`' | '~'))?;
        let length = rest
            .chars()
            .take_while(|character| *character == marker)
            .count();
        (length >= 3).then_some(Self { marker, length })
    }

    fn closes(self, line: &str) -> bool {
        let Some(rest) = without_indent(line) else {
            return false;
        };
        let length = rest
            .chars()
            .take_while(|character| *character == self.marker)
            .count();
        length >= self.length && rest.trim_start_matches(self.marker).trim().is_empty()
    }
}

/// Whether a line is the section's own heading: `##`, whitespace, then
/// `changelog` in any letter case, with nothing after but whitespace.
pub(super) fn is_changelog_heading(line: &str) -> bool {
    line.strip_prefix("##")
        .filter(|rest| rest.starts_with(char::is_whitespace))
        .is_some_and(|rest| rest.trim().eq_ignore_ascii_case("changelog"))
}

/// Whether a line ends the section: an unindented level-1 or level-2 heading.
pub(super) fn ends_section(line: &str) -> bool {
    heading_level(line).is_some_and(|level| level <= 2)
}

/// Whether a line is any ATX heading, indented by at most three spaces.
pub(super) fn is_any_heading(line: &str) -> bool {
    without_indent(line).and_then(heading_level).is_some()
}

fn heading_level(line: &str) -> Option<usize> {
    let level = line
        .chars()
        .take_while(|character| *character == '#')
        .count();
    let rest = line.trim_start_matches('#');
    let admitted =
        (1..=6).contains(&level) && (rest.is_empty() || rest.starts_with(char::is_whitespace));
    admitted.then_some(level)
}

/// Splits a top-level list item into its marker (with trailing whitespace) and
/// its text: `-`, `*`, `+`, or digits followed by `.` or `)`.
pub(super) fn list_item(line: &str) -> Option<(&str, &str)> {
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    let marker_length = if digits == 0 {
        line.starts_with(['-', '*', '+']).then_some(1)?
    } else {
        let delimiter = line.get(digits..)?;
        delimiter
            .starts_with(['.', ')'])
            .then(|| digits.checked_add(1))??
    };
    let after_marker = line.get(marker_length..)?;
    let text = after_marker.trim_start();
    if text.len() == after_marker.len() || text.is_empty() {
        return None;
    }
    let split = line.len().checked_sub(text.len())?;
    Some((line.get(..split)?, text))
}

fn without_indent(line: &str) -> Option<&str> {
    let rest = line.trim_start_matches(' ');
    let indent = line.len().checked_sub(rest.len())?;
    (indent <= 3).then_some(rest)
}
