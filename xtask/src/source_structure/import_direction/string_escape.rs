//! This module owns decoding the escapes of a quoted Rust string literal.
//!
//! The import law reads one string value, the file named by `#[path]`, and
//! the compiler reads that value after decoding its escapes.

use std::iter::Peekable;
use std::str::Chars;

/// Decodes `contents`, the text between the quotes of a non-raw string.
///
/// An escape the compiler would reject is kept as written: the result then
/// names no real file, and the module is refused as missing its file.
pub(super) fn decoded(contents: &str) -> String {
    let mut decoded = String::with_capacity(contents.len());
    let mut characters = contents.chars().peekable();
    while let Some(character) = characters.next() {
        if character != '\\' {
            decoded.push(character);
            continue;
        }
        let Some(escape) = characters.next() else {
            decoded.push(character);
            break;
        };
        match escaped(escape, &mut characters) {
            Escape::Character(value) => decoded.push(value),
            Escape::Continuation => {}
            Escape::Unknown(kept) => {
                decoded.push(character);
                decoded.push_str(&kept);
            }
        }
    }
    decoded
}

enum Escape {
    Character(char),
    /// A backslash before a newline joins lines and skips the space, tab,
    /// LF and CR that follow; any other whitespace is content.
    Continuation,
    /// Not an escape the compiler accepts; the text consumed after `\`.
    Unknown(String),
}

fn escaped(escape: char, rest: &mut Peekable<Chars<'_>>) -> Escape {
    match escape {
        'n' => Escape::Character('\n'),
        'r' => Escape::Character('\r'),
        't' => Escape::Character('\t'),
        '0' => Escape::Character('\0'),
        '\\' | '\'' | '"' => Escape::Character(escape),
        '\n' => {
            while rest
                .next_if(|next| matches!(next, ' ' | '\t' | '\n' | '\r'))
                .is_some()
            {}
            Escape::Continuation
        }
        'x' => {
            let digits: String = rest.by_ref().take(2).collect();
            code_point(&digits, 0x7f)
                .map_or_else(|| Escape::Unknown(format!("x{digits}")), Escape::Character)
        }
        'u' => {
            let body: String = rest.by_ref().take_while(|next| *next != '}').collect();
            body.strip_prefix('{')
                .and_then(|digits| code_point(&digits.replace('_', ""), 0x0010_ffff))
                .map_or_else(|| Escape::Unknown(format!("u{body}}}")), Escape::Character)
        }
        other => Escape::Unknown(other.to_string()),
    }
}

fn code_point(digits: &str, maximum: u32) -> Option<char> {
    u32::from_str_radix(digits, 16)
        .ok()
        .filter(|value| *value <= maximum)
        .and_then(char::from_u32)
}

#[cfg(test)]
mod tests {
    use super::decoded;

    /// Oracle: the Rust reference's table of quote, ASCII and Unicode escapes.
    #[test]
    fn every_string_escape_decodes_to_the_character_it_denotes() {
        assert_eq!(
            decoded(r#"a\n\r\t\0\\\'\"\x41\u{1F600}\u{00_41}z"#),
            "a\n\r\t\0\\'\"A\u{1F600}Az"
        );
    }

    #[test]
    fn a_line_continuation_joins_lines_and_drops_leading_whitespace() {
        assert_eq!(decoded("a\\\n    b"), "ab");
    }

    /// Oracle: the Rust reference skips only space, tab, LF and CR after a
    /// string continuation; U+00A0 is content.
    #[test]
    fn a_line_continuation_keeps_whitespace_the_compiler_keeps() {
        assert_eq!(decoded("a\\\n \t\r\n\u{a0}b"), "a\u{a0}b");
    }

    #[test]
    fn an_escape_the_compiler_rejects_is_kept_as_written() {
        assert_eq!(decoded(r"\q\xZZ\u{110000}\xff"), r"\q\xZZ\u{110000}\xff");
    }
}
