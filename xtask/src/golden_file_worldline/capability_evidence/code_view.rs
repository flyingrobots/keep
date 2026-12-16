//! This module owns the code-only view of a scanned Rust source file.
//!
//! The capability-evidence scanners read `#[test]`, `#[path]` and `mod`
//! declarations line by line. Text inside `/* ... */` is never compiled, and
//! text inside a string or character literal is data, not a declaration: a
//! test fixture holding `#[test]\nfn law()` defines no test. So the scanners
//! read this view, where block-comment characters and literal contents each
//! become one space. Delimiters, `//` line comments and every newline are
//! kept, so the view has the same lines as the source and each character sits
//! at the same position in its line. The one difference is at a line's end: a
//! CRLF line that ends inside a literal or comment keeps its `\r` as a space,
//! which `str::lines` does not strip, so that view line is one character
//! longer. A caller that needs a literal's value, such as a `#[path]`
//! attribute, finds it in the view and reads the same characters from the
//! source. Block comments nest, as they do in Rust.
//!
//! A `/*` opens nothing inside a `//` line comment, a string literal (ordinary,
//! or raw `r"…"`/`br#"…"#`/`cr##"…"##` with any number of `#`) or a character
//! literal. An unterminated block comment or literal blanks the rest of the
//! file; that can only hide a declaration, so it refuses evidence rather than
//! admitting it. The view is lexical, not a parser: it does not evaluate
//! macros or `#[cfg]`.

use std::iter::Peekable;
use std::str::Chars;

/// The longest character-literal escape: `\u{10FFFF}` is ten characters.
const MAX_CHAR_ESCAPE: usize = 10;

/// `text` with block comments and literal contents replaced by spaces, newlines kept.
pub(super) fn code_view(text: &str) -> String {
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
        let raw_prefix = current == 'r' && starts_literal_prefix(&output);
        output.push(current);
        match current {
            'r' if raw_prefix => copy_raw_string(&mut chars, &mut output),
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
        // Depth cannot overflow: each level consumes two input characters and
        // the input is bounded by `MAX_SOURCE_BYTES`, so saturation never
        // engages; Clippy requires the saturating form over checked fallbacks.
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

/// Blanks an ordinary string literal's contents after its opening quote and
/// copies its closing quote.
fn copy_string(chars: &mut Peekable<Chars<'_>>, output: &mut String) {
    while let Some(next) = chars.next() {
        match next {
            '\\' => {
                blank(next, output);
                if let Some(escaped) = chars.next() {
                    blank(escaped, output);
                }
            }
            '"' => {
                output.push(next);
                return;
            }
            _ => blank(next, output),
        }
    }
}

/// Pushes a newline as itself and any other literal character as a space.
fn blank(character: char, output: &mut String) {
    output.push(if character == '\n' { '\n' } else { ' ' });
}

/// True when an `r` pushed after `output` begins a literal prefix: it follows
/// no identifier character, or follows a lone `b` or `c` prefix (`br`, `cr`).
fn starts_literal_prefix(output: &str) -> bool {
    let mut before = output.chars().rev();
    match before.next() {
        None => true,
        Some('b' | 'c') => before
            .next()
            .is_none_or(|previous| !is_identifier(previous)),
        Some(previous) => !is_identifier(previous),
    }
}

fn is_identifier(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

/// Copies a raw string after its `r`: `#`*N, `"`, blanked body, `"`, `#`*N.
/// Copies nothing when no `"` follows the hashes, as in an identifier `r#name`.
fn copy_raw_string(chars: &mut Peekable<Chars<'_>>, output: &mut String) {
    let mut look = chars.clone();
    let mut hashes: usize = 0;
    while look.next_if_eq(&'#').is_some() {
        hashes = hashes.checked_add(1).unwrap_or(hashes);
    }
    if look.next() != Some('"') {
        return;
    }
    for _ in 0..=hashes {
        output.extend(chars.next());
    }
    while let Some(next) = chars.next() {
        if next == '"' && closes_raw_string(chars, hashes) {
            output.push(next);
            for _ in 0..hashes {
                output.extend(chars.next());
            }
            return;
        }
        blank(next, output);
    }
}

/// True when the next `hashes` characters are all `#`.
fn closes_raw_string(chars: &Peekable<Chars<'_>>, hashes: usize) -> bool {
    let closing = chars
        .clone()
        .take(hashes)
        .filter(|next| *next == '#')
        .count();
    closing == hashes
}

/// Blanks a character literal's contents after its opening quote and copies
/// its closing quote; a lifetime copies nothing.
fn copy_char_literal(chars: &mut Peekable<Chars<'_>>, output: &mut String) {
    let mut look = chars.clone().take(MAX_CHAR_ESCAPE.saturating_add(1));
    let length = match look.next() {
        // Skip the escaped character itself, so `'\''` closes at the second
        // quote, not at the escaped one.
        Some('\\') => look.next().and_then(|_| {
            look.take(MAX_CHAR_ESCAPE)
                .position(|next| next == '\'')
                .and_then(|closing| closing.checked_add(3))
        }),
        Some(_) if look.next() == Some('\'') => Some(2),
        _ => None,
    };
    // `length` counts the closing quote, which stays; the contents before it
    // become spaces.
    let contents = length
        .and_then(|counted| counted.checked_sub(1))
        .unwrap_or(0);
    for next in chars.by_ref().take(contents) {
        blank(next, output);
    }
    if length.is_some() {
        output.extend(chars.next());
    }
}

#[cfg(test)]
mod tests {
    use super::code_view;

    #[test]
    fn block_comments_become_spaces_and_keep_their_newlines() {
        assert_eq!(code_view("a/* b\nc */d"), String::from("a    \n    d"));
    }

    #[test]
    fn comment_openers_inside_literals_and_line_comments_open_nothing() {
        let source = "let s = \"/*\"; let c = '\"'; // /* note\nmod law;\n";
        assert_eq!(
            code_view(source),
            String::from("let s = \"  \"; let c = ' '; // /* note\nmod law;\n")
        );
    }

    const COMMENTED_LAW: &str = "/*\nmod law;\n*/\n";

    fn hides_commented_law(prefix: &str) -> bool {
        !code_view(&format!("{prefix}{COMMENTED_LAW}")).contains("mod law")
    }

    #[test]
    fn a_raw_string_ending_in_a_backslash_does_not_expose_a_later_comment() {
        assert!(hides_commented_law("let path = r\"C:\\\";\n"));
    }

    #[test]
    fn a_hashed_raw_string_holding_quotes_does_not_expose_a_later_comment() {
        assert!(hides_commented_law("let s = r#\"say \"hi\"#;\n"));
        assert!(hides_commented_law("let s = br##\"a \"# b\"##;\n"));
    }

    #[test]
    fn a_comment_opener_inside_a_raw_string_opens_nothing() {
        assert_eq!(
            code_view("let s = r#\"/*\"#;\nmod law;\n"),
            String::from("let s = r#\"  \"#;\nmod law;\n")
        );
    }

    #[test]
    fn an_unterminated_comment_blanks_the_rest_of_the_file() {
        assert_eq!(
            code_view("mod a;\n/* open\nmod law;\n"),
            String::from("mod a;\n       \n        \n")
        );
    }

    #[test]
    fn quote_and_lifetime_literals_do_not_expose_a_later_comment() {
        assert!(hides_commented_law(
            "fn f<'a>(x: &'a str) { let q = '\\''; }\n"
        ));
        assert!(hides_commented_law("let q = b'\"';\n"));
        assert!(hides_commented_law("let q = ['\\'','\"'];\n"));
        assert!(hides_commented_law("let q = ['\\\\', '\"'];\n"));
    }

    #[test]
    fn literal_contents_become_spaces_and_keep_their_newlines() {
        assert_eq!(
            code_view("const F: &str = \"\n#[test]\nfn law() {}\n\";\n"),
            String::from("const F: &str = \"\n       \n           \n\";\n")
        );
        assert_eq!(
            code_view("let r = br#\"mod law;\"#; let e = \"\\\"mod\";"),
            String::from("let r = br#\"        \"#; let e = \"     \";")
        );
    }

    #[test]
    fn the_view_keeps_every_line_at_its_source_width_without_crlf() {
        let source = "/* é */ #[path = \"dé.rs\"]\nlet c = 'é'; // ünïcode\n";
        let widths =
            |text: &str| -> Vec<usize> { text.lines().map(|line| line.chars().count()).collect() };
        assert_eq!(widths(&code_view(source)), widths(source));
    }
}
