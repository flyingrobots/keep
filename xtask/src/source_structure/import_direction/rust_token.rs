//! This module owns the lexical reduction of Rust source to path-bearing tokens.
//!
//! Comments and literal contents never reach the import law, so a path
//! mentioned in documentation or in a string is not an import. Only the
//! token classes the law reads are kept apart; numbers, characters and
//! lifetimes collapse into one opaque literal.

use super::string_escape::decoded;

/// One lexical unit the import law distinguishes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum RustToken {
    /// An identifier written plainly, which may be a keyword.
    Identifier(String),
    /// An identifier written `r#name`, held without its prefix. It denotes
    /// the same name as `name` and is never a keyword.
    RawIdentifier(String),
    /// One punctuation character; `::` arrives as two colons.
    Punctuation(char),
    /// A string literal's value: escapes decoded, or verbatim for a raw string.
    StringLiteral(String),
    /// A number, character, byte or lifetime.
    OpaqueLiteral,
}

impl RustToken {
    /// The name this token denotes, however it is spelled. Everything that
    /// resolves or compares names reads this.
    pub(super) fn name(&self) -> Option<&str> {
        match self {
            Self::Identifier(name) | Self::RawIdentifier(name) => Some(name),
            _ => None,
        }
    }

    /// The word this token may be a keyword as. A raw identifier answers
    /// `None`: `r#use` introduces no item. Everything that recognises a
    /// keyword reads this.
    pub(super) fn keyword(&self) -> Option<&str> {
        match self {
            Self::Identifier(word) => Some(word),
            _ => None,
        }
    }
}

/// The construct that reached the end of the source without its terminator.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum UnterminatedConstruct {
    BlockComment,
    CharacterLiteral,
    RawStringLiteral,
    StringLiteral,
}

impl UnterminatedConstruct {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::BlockComment => "block comment",
            Self::CharacterLiteral => "character literal",
            Self::RawStringLiteral => "raw string literal",
            Self::StringLiteral => "string literal",
        }
    }
}

/// A source the lexer refuses instead of guessing where a token ends.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct RustTokenError {
    pub(crate) construct: UnterminatedConstruct,
    /// Byte offset at which the unterminated construct opens.
    pub(crate) offset: usize,
}

struct Cursor<'source> {
    source: &'source str,
    rest: &'source str,
}

impl<'source> Cursor<'source> {
    const fn offset(&self) -> usize {
        self.source.len().saturating_sub(self.rest.len())
    }

    fn peek(&self) -> Option<char> {
        self.rest.chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let mut characters = self.rest.chars();
        let character = characters.next()?;
        self.rest = characters.as_str();
        Some(character)
    }

    fn eat(&mut self, prefix: &str) -> bool {
        self.rest.strip_prefix(prefix).is_some_and(|rest| {
            self.rest = rest;
            true
        })
    }

    fn take_while(&mut self, admitted: impl Fn(char) -> bool) -> &'source str {
        let end = self
            .rest
            .find(|character| !admitted(character))
            .unwrap_or(self.rest.len());
        let (taken, rest) = self.rest.split_at(end);
        self.rest = rest;
        taken
    }

    const fn refusal(construct: UnterminatedConstruct, offset: usize) -> RustTokenError {
        RustTokenError { construct, offset }
    }
}

/// Reduces `source` to tokens, refusing any unterminated comment or literal.
pub(super) fn tokens(source: &str) -> Result<Vec<RustToken>, RustTokenError> {
    let mut cursor = Cursor {
        source,
        rest: source,
    };
    let mut tokens = Vec::new();
    while let Some(character) = cursor.peek() {
        let start = cursor.offset();
        if character.is_whitespace() {
            cursor.bump();
        } else if cursor.eat("//") {
            cursor.take_while(|character| character != '\n');
        } else if cursor.eat("/*") {
            block_comment(&mut cursor, start)?;
        } else if let Some(token) = literal(&mut cursor, start)? {
            tokens.push(token);
        } else if is_identifier_start(character) {
            tokens.push(identifier(&mut cursor));
        } else if character.is_ascii_digit() {
            cursor.take_while(is_identifier_continue);
            tokens.push(RustToken::OpaqueLiteral);
        } else {
            cursor.bump();
            tokens.push(RustToken::Punctuation(character));
        }
    }
    Ok(tokens)
}

fn is_identifier_start(character: char) -> bool {
    character == '_' || character.is_alphabetic()
}

fn is_identifier_continue(character: char) -> bool {
    character == '_' || character.is_alphanumeric()
}

fn identifier(cursor: &mut Cursor<'_>) -> RustToken {
    let word = cursor.take_while(is_identifier_continue);
    let raw = word == "r"
        && cursor
            .rest
            .strip_prefix('#')
            .and_then(|rest| rest.chars().next())
            .is_some_and(is_identifier_start);
    if raw {
        cursor.bump();
        return RustToken::RawIdentifier(cursor.take_while(is_identifier_continue).to_owned());
    }
    RustToken::Identifier(word.to_owned())
}

/// Rust block comments nest, so the comment ends only when every opener closed.
fn block_comment(cursor: &mut Cursor<'_>, start: usize) -> Result<(), RustTokenError> {
    let mut open = 1_usize;
    while open > 0 {
        if cursor.eat("/*") {
            open = open.saturating_add(1);
        } else if cursor.eat("*/") {
            open = open.saturating_sub(1);
        } else if cursor.bump().is_none() {
            return Err(Cursor::refusal(UnterminatedConstruct::BlockComment, start));
        }
    }
    Ok(())
}

fn literal(cursor: &mut Cursor<'_>, start: usize) -> Result<Option<RustToken>, RustTokenError> {
    if let Some(hashes) = raw_string_opening(cursor) {
        return raw_string(cursor, hashes, start).map(Some);
    }
    if cursor.eat("\"") || cursor.eat("b\"") || cursor.eat("c\"") {
        return quoted_string(cursor, start).map(Some);
    }
    if cursor.eat("b'") {
        return character_literal(cursor, start).map(Some);
    }
    if cursor.eat("'") {
        return quote(cursor, start).map(Some);
    }
    Ok(None)
}

/// Consumes a raw string opener and returns its hash count; `r#name` is not one.
fn raw_string_opening(cursor: &mut Cursor<'_>) -> Option<usize> {
    for prefix in ["r", "br", "cr"] {
        let Some(after) = cursor.rest.strip_prefix(prefix) else {
            continue;
        };
        let body = after.trim_start_matches('#');
        if let Some(rest) = body.strip_prefix('"') {
            cursor.rest = rest;
            return Some(after.len().saturating_sub(body.len()));
        }
    }
    None
}

fn raw_string(
    cursor: &mut Cursor<'_>,
    hashes: usize,
    start: usize,
) -> Result<RustToken, RustTokenError> {
    let terminator = format!("\"{}", "#".repeat(hashes));
    let (contents, rest) = cursor
        .rest
        .split_once(terminator.as_str())
        .ok_or_else(|| Cursor::refusal(UnterminatedConstruct::RawStringLiteral, start))?;
    cursor.rest = rest;
    Ok(RustToken::StringLiteral(contents.to_owned()))
}

fn quoted_string(cursor: &mut Cursor<'_>, start: usize) -> Result<RustToken, RustTokenError> {
    let mut contents = String::new();
    loop {
        let character = cursor
            .bump()
            .ok_or_else(|| Cursor::refusal(UnterminatedConstruct::StringLiteral, start))?;
        if character == '"' {
            return Ok(RustToken::StringLiteral(decoded(&contents)));
        }
        contents.push(character);
        if character == '\\' {
            contents.extend(cursor.bump());
        }
    }
}

/// After an apostrophe: `'x'` and `'\n'` are characters, `'name` is a lifetime.
fn quote(cursor: &mut Cursor<'_>, start: usize) -> Result<RustToken, RustTokenError> {
    let mut ahead = cursor.rest.chars();
    let first = ahead.next();
    let second = ahead.next();
    if first == Some('\\') || (first.is_some() && second == Some('\'')) {
        return character_literal(cursor, start);
    }
    // A raw lifetime `'r#name` is one token; its name is never a keyword.
    cursor.eat("r#");
    cursor.take_while(is_identifier_continue);
    Ok(RustToken::OpaqueLiteral)
}

fn character_literal(cursor: &mut Cursor<'_>, start: usize) -> Result<RustToken, RustTokenError> {
    loop {
        match cursor.bump() {
            Some('\'') => return Ok(RustToken::OpaqueLiteral),
            Some('\\') => {
                cursor.bump();
            }
            Some(character) if character != '\n' => {}
            _ => {
                return Err(Cursor::refusal(
                    UnterminatedConstruct::CharacterLiteral,
                    start,
                ));
            }
        }
    }
}

#[cfg(test)]
#[path = "rust_token_tests.rs"]
mod tests;
