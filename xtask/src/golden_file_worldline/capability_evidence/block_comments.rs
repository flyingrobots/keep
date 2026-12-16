//! This module owns the comment-free view of a scanned Rust source file.
//!
//! The capability-evidence scanners read `#[test]`, `#[path]` and `mod`
//! declarations line by line. Text inside `/* ... */` is never compiled, so
//! the scanners read this view instead. Every block-comment character becomes
//! a space and every newline is kept, so line numbers and line structure do not
//! change. Block comments nest, as they do in Rust.
//!
//! A `/*` opens nothing inside a `//` line comment, an ordinary `"..."` string
//! literal or a character literal, so those are copied through unchanged. Raw
//! strings are not recognised. A `/*` inside one blanks the text after it, and
//! an unterminated block comment blanks the rest of the file. Both errors can
//! only hide a declaration, so they refuse evidence rather than admit it.

use std::iter::Peekable;
use std::str::Chars;

/// The longest character-literal escape: `\u{10FFFF}` is ten characters.
const MAX_CHAR_ESCAPE: usize = 10;

/// `text` with every block comment replaced by spaces, newlines kept.
pub(super) fn without_block_comments(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut depth: usize = 0;
    while let Some(current) = chars.next() {
        if depth > 0 {
            depth = comment_step(current, &mut chars, depth, &mut output);
            continue;
        }
        if current == '/' && chars.peek() == Some(&'*') {
            chars.next();
            output.push_str("  ");
            depth = 1;
            continue;
        }
        output.push(current);
        match current {
            '/' if chars.peek() == Some(&'/') => copy_line(&mut chars, &mut output),
            '"' => copy_string(&mut chars, &mut output),
            '\'' => copy_char_literal(&mut chars, &mut output),
            _ => {}
        }
    }
    output
}

/// Consumes one character inside a block comment and returns the new depth.
fn comment_step(
    current: char,
    chars: &mut Peekable<Chars<'_>>,
    depth: usize,
    output: &mut String,
) -> usize {
    match (current, chars.peek()) {
        ('*', Some('/')) => {
            chars.next();
            output.push_str("  ");
            depth.saturating_sub(1)
        }
        ('/', Some('*')) => {
            chars.next();
            output.push_str("  ");
            depth.saturating_add(1)
        }
        ('\n', _) => {
            output.push('\n');
            depth
        }
        _ => {
            output.push(' ');
            depth
        }
    }
}

/// Copies the rest of a `//` line comment, up to but excluding its newline.
fn copy_line(chars: &mut Peekable<Chars<'_>>, output: &mut String) {
    while let Some(next) = chars.next_if(|next| *next != '\n') {
        output.push(next);
    }
}

/// Copies an ordinary string literal after its opening quote.
fn copy_string(chars: &mut Peekable<Chars<'_>>, output: &mut String) {
    while let Some(next) = chars.next() {
        output.push(next);
        match next {
            '\\' => output.extend(chars.next()),
            '"' => return,
            _ => {}
        }
    }
}

/// Copies a character literal after its opening quote; a lifetime copies nothing.
fn copy_char_literal(chars: &mut Peekable<Chars<'_>>, output: &mut String) {
    let mut look = chars.clone().take(MAX_CHAR_ESCAPE.saturating_add(1));
    let length = match look.next() {
        Some('\\') => look
            .take(MAX_CHAR_ESCAPE)
            .position(|next| next == '\'')
            .and_then(|closing| closing.checked_add(2)),
        Some(_) if look.next() == Some('\'') => Some(2),
        _ => None,
    };
    for _ in 0..length.unwrap_or(0) {
        output.extend(chars.next());
    }
}

#[cfg(test)]
mod tests {
    use super::without_block_comments;

    #[test]
    fn block_comments_become_spaces_and_keep_their_newlines() {
        assert_eq!(
            without_block_comments("a/* b\nc */d"),
            String::from("a    \n    d")
        );
    }

    #[test]
    fn comment_openers_inside_literals_and_line_comments_open_nothing() {
        let source = "let s = \"/*\"; let c = '\"'; // /* note\nmod law;\n";
        assert_eq!(without_block_comments(source), String::from(source));
    }
}
