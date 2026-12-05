//! This module owns strict parsing of the canonical JSON profile.
//!
//! The parser admits exactly the bytes the writer in `canonical_json`
//! produces and refuses every other spelling of the same value. It reads
//! nothing but its input, allocates no more than the input's length, and
//! recurses no deeper than [`JSON_MAXIMUM_DEPTH`].

use std::cmp::Ordering;

use super::canonical_json::{JsonValue, member_order};
use super::canonical_json_error::CanonicalJsonError;
use super::{JSON_MAXIMUM_DEPTH, JSON_MAXIMUM_INTEGER};

/// Parses one canonical value that must fill the whole input.
pub(super) fn parse(input: &[u8]) -> Result<JsonValue, CanonicalJsonError> {
    let text = std::str::from_utf8(input).map_err(|error| CanonicalJsonError::InvalidUtf8 {
        valid_up_to: error.valid_up_to(),
    })?;
    let mut parser = Parser { text, offset: 0 };
    let value = parser.value(0)?;
    if parser.offset == text.len() {
        Ok(value)
    } else {
        Err(CanonicalJsonError::TrailingBytes {
            offset: parser.offset,
        })
    }
}

struct Parser<'input> {
    text: &'input str,
    /// Always on a character boundary: it only moves past ASCII bytes or to
    /// the position of one.
    offset: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.offset).copied()
    }

    const fn advance(&mut self, count: usize) {
        self.offset = self.offset.saturating_add(count);
    }

    /// Names why the byte at the cursor cannot stand where it does.
    fn refusal(&self) -> CanonicalJsonError {
        let offset = self.offset;
        match self.peek() {
            None => CanonicalJsonError::UnexpectedEnd,
            Some(b' ' | b'\t' | b'\n' | b'\r') => CanonicalJsonError::Whitespace { offset },
            Some(found) => CanonicalJsonError::UnexpectedByte { offset, found },
        }
    }

    fn expect(&mut self, wanted: u8) -> Result<(), CanonicalJsonError> {
        if self.peek() == Some(wanted) {
            self.advance(1);
            Ok(())
        } else {
            Err(self.refusal())
        }
    }

    /// Parses one value that `depth` containers already enclose.
    fn value(&mut self, depth: usize) -> Result<JsonValue, CanonicalJsonError> {
        let offset = self.offset;
        match self.peek() {
            Some(b'{') => self.object(depth),
            Some(b'[') => self.array(depth),
            Some(b'"') => self.string().map(JsonValue::String),
            Some(b'0'..=b'9') => self.number().map(JsonValue::Unsigned),
            Some(b't' | b'f' | b'n') => Err(CanonicalJsonError::UnsupportedLiteral { offset }),
            Some(b'-' | b'+' | b'.') => {
                Err(CanonicalJsonError::NumberNotUnsignedInteger { offset })
            }
            _ => Err(self.refusal()),
        }
    }

    /// Steps past a container's opening byte and returns the depth inside it.
    const fn enter(&mut self, depth: usize) -> Result<usize, CanonicalJsonError> {
        if depth >= JSON_MAXIMUM_DEPTH {
            return Err(CanonicalJsonError::DepthExceeded {
                offset: self.offset,
                maximum: JSON_MAXIMUM_DEPTH,
            });
        }
        self.advance(1);
        Ok(depth.saturating_add(1))
    }

    /// After an item: a comma continues the container and `closer` ends it.
    fn closes(&mut self, closer: u8) -> Result<bool, CanonicalJsonError> {
        match self.peek() {
            Some(b',') => {
                self.advance(1);
                Ok(false)
            }
            Some(byte) if byte == closer => {
                self.advance(1);
                Ok(true)
            }
            _ => Err(self.refusal()),
        }
    }

    fn object(&mut self, depth: usize) -> Result<JsonValue, CanonicalJsonError> {
        let inside = self.enter(depth)?;
        let mut members: Vec<(String, JsonValue)> = Vec::new();
        if self.peek() == Some(b'}') {
            self.advance(1);
            return Ok(JsonValue::Object(members));
        }
        loop {
            let offset = self.offset;
            if self.peek() != Some(b'"') {
                return Err(self.refusal());
            }
            let name = self.string()?;
            member_follows(&members, &name, offset)?;
            self.expect(b':')?;
            let value = self.value(inside)?;
            members.push((name, value));
            if self.closes(b'}')? {
                return Ok(JsonValue::Object(members));
            }
        }
    }

    fn array(&mut self, depth: usize) -> Result<JsonValue, CanonicalJsonError> {
        let inside = self.enter(depth)?;
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.advance(1);
            return Ok(JsonValue::Array(items));
        }
        loop {
            items.push(self.value(inside)?);
            if self.closes(b']')? {
                return Ok(JsonValue::Array(items));
            }
        }
    }

    fn number(&mut self) -> Result<u64, CanonicalJsonError> {
        let offset = self.offset;
        let mut value = 0_u64;
        let mut digits = 0_usize;
        while let Some(byte @ b'0'..=b'9') = self.peek() {
            if digits != 0 && value == 0 {
                return Err(CanonicalJsonError::NumberLeadingZero { offset });
            }
            value = value
                .checked_mul(10)
                .and_then(|scaled| scaled.checked_add(u64::from(byte.saturating_sub(b'0'))))
                .filter(|grown| *grown <= JSON_MAXIMUM_INTEGER)
                .ok_or(CanonicalJsonError::NumberExceedsMaximum {
                    offset,
                    maximum: JSON_MAXIMUM_INTEGER,
                })?;
            digits = digits.saturating_add(1);
            self.advance(1);
        }
        if matches!(self.peek(), Some(b'.' | b'e' | b'E')) {
            return Err(CanonicalJsonError::NumberNotUnsignedInteger {
                offset: self.offset,
            });
        }
        Ok(value)
    }

    /// Parses a string whose opening quote is at the cursor.
    fn string(&mut self) -> Result<String, CanonicalJsonError> {
        self.advance(1);
        let mut value = String::new();
        loop {
            let literal_end = self.literal_end();
            let literal = self
                .text
                .get(self.offset..literal_end)
                .ok_or(CanonicalJsonError::UnexpectedEnd)?;
            value.push_str(literal);
            self.offset = literal_end;
            match self.peek() {
                None => return Err(CanonicalJsonError::UnexpectedEnd),
                Some(b'"') => {
                    self.advance(1);
                    return Ok(value);
                }
                Some(b'\\') => value.push(self.escape()?),
                Some(_) => {
                    return Err(CanonicalJsonError::ControlCharacterUnescaped {
                        offset: self.offset,
                    });
                }
            }
        }
    }

    /// The offset of the next quote, backslash or control character, or the
    /// input's end. Each is one ASCII byte, so the offset is a boundary.
    fn literal_end(&self) -> usize {
        let rest = self.text.as_bytes().get(self.offset..).unwrap_or_default();
        rest.iter()
            .position(|byte| matches!(byte, b'"' | b'\\' | 0..=0x1f))
            .map_or(self.text.len(), |length| self.offset.saturating_add(length))
    }

    /// Parses an escape whose backslash is at the cursor.
    fn escape(&mut self) -> Result<char, CanonicalJsonError> {
        let offset = self.offset;
        self.advance(1);
        let character = match self.peek() {
            None => return Err(CanonicalJsonError::UnexpectedEnd),
            Some(b'"') => '"',
            Some(b'\\') => '\\',
            Some(b'b') => '\u{8}',
            Some(b't') => '\t',
            Some(b'n') => '\n',
            Some(b'f') => '\u{c}',
            Some(b'r') => '\r',
            Some(b'u') => return self.unicode_escape(offset),
            Some(_) => return Err(CanonicalJsonError::EscapeNotCanonical { offset }),
        };
        self.advance(1);
        Ok(character)
    }

    /// Parses the four digits of a `\u` escape whose `u` is at the cursor.
    /// Only a control character with no two-character form is written so.
    fn unicode_escape(&mut self, offset: usize) -> Result<char, CanonicalJsonError> {
        self.advance(1);
        let end = self.offset.saturating_add(4);
        let digits = self
            .text
            .as_bytes()
            .get(self.offset..end)
            .ok_or(CanonicalJsonError::UnexpectedEnd)?;
        let character = match digits {
            [b'0', b'0', b'0', low @ (b'0'..=b'7' | b'b' | b'e' | b'f')] => hex_digit(*low),
            [b'0', b'0', b'1', low @ (b'0'..=b'9' | b'a'..=b'f')] => {
                hex_digit(*low).and_then(|value| value.checked_add(16))
            }
            _ => None,
        }
        .and_then(char::from_u32)
        .ok_or(CanonicalJsonError::EscapeNotCanonical { offset })?;
        self.offset = end;
        Ok(character)
    }
}

fn hex_digit(byte: u8) -> Option<u32> {
    char::from(byte).to_digit(16)
}

/// Requires `name` to sort strictly after every member already read.
fn member_follows(
    members: &[(String, JsonValue)],
    name: &str,
    offset: usize,
) -> Result<(), CanonicalJsonError> {
    let Some((previous, _)) = members.last() else {
        return Ok(());
    };
    if member_order(previous, name) == Ordering::Less {
        return Ok(());
    }
    let name = name.to_owned();
    if members.iter().any(|(earlier, _)| *earlier == name) {
        Err(CanonicalJsonError::MemberDuplicated { offset, name })
    } else {
        Err(CanonicalJsonError::MemberOutOfOrder { offset, name })
    }
}
