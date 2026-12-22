//! The tokens of PGN (PGN standard, section 7), read from a byte slice in place.
//!
//! A [`Cursor`] walks the input: it skips whitespace and hands out tags and words as slices of it. It never indexes out of bounds, so no input makes it panic, and every token it reads takes at least one byte, so the reader always advances.

use crate::{PgnError, PgnErrorKind};

/// A place in the input.
#[derive(Clone, Debug)]
pub(crate) struct Cursor<'input> {
    input: &'input [u8],
    /// Where the input's first line starts, past a byte-order mark.
    start: usize,
    offset: usize,
}

/// A tag pair's name and raw value.
pub(crate) type Tag<'input> = (&'input [u8], &'input [u8]);

/// Whitespace between tokens: space, tab, line feed, carriage return, vertical tab and form feed.
const fn is_whitespace(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0B | 0x0C)
}

/// A byte of a symbol, such as a tag's name: a letter, a digit, `_`, `+`, `#`, `=`, `:` or `-` (PGN standard, section 7).
const fn is_symbol(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'+' | b'#' | b'=' | b':' | b'-')
}

/// A byte that ends a word of the movetext: whitespace, or a byte starting a token of its own.
const fn ends_word(byte: u8) -> bool {
    is_whitespace(byte) || matches!(byte, b'{' | b'}' | b'(' | b')' | b'[' | b';' | b'$')
}

impl<'input> Cursor<'input> {
    /// A cursor on the first line of `input`, starting at `start`.
    pub(crate) const fn new(input: &'input [u8], start: usize) -> Cursor<'input> {
        Cursor {
            input,
            start,
            offset: start,
        }
    }

    /// The offset of the next byte.
    pub(crate) const fn offset(&self) -> usize {
        self.offset
    }

    /// Moves past the next byte, a token of its own such as a parenthesis.
    pub(crate) fn advance(&mut self) {
        self.offset = (self.offset + 1).min(self.input.len());
    }

    /// The next byte, if any.
    pub(crate) fn peek(&self) -> Option<u8> {
        self.input.get(self.offset).copied()
    }

    /// The bytes from `start` to `end`, empty when out of bounds.
    fn slice(&self, start: usize, end: usize) -> &'input [u8] {
        self.input.get(start..end).unwrap_or_default()
    }

    /// The offset of the first byte from `from` on that is neither a space nor a tab.
    fn after_spaces(&self, mut from: usize) -> usize {
        while matches!(self.input.get(from), Some(b' ' | b'\t')) {
            from += 1;
        }
        from
    }

    /// The offset of the first line feed from `from` on, or the input's end.
    fn line_end(&self, from: usize) -> usize {
        let rest = self.input.get(from..).unwrap_or_default();
        rest.iter()
            .position(|&byte| byte == b'\n')
            .map_or(self.input.len(), |index| from + index)
    }

    /// Whether the cursor is in the first column of a line.
    fn at_line_start(&self) -> bool {
        self.offset == self.start
            || self.offset.checked_sub(1).and_then(|previous| self.input.get(previous)) == Some(&b'\n')
    }

    /// Skips whitespace, and the lines escaped by a `%` in their first column (PGN standard, section 6).
    pub(crate) fn skip_blanks(&mut self) {
        loop {
            match self.peek() {
                Some(byte) if is_whitespace(byte) => self.offset += 1,
                Some(b'%') if self.at_line_start() => self.offset = self.line_end(self.offset),
                _ => break,
            }
        }
    }

    /// Reads a brace comment, the cursor on its `{`, and returns the bytes between the braces (PGN standard, section 5): it ends at the first `}`, comments do not nest.
    pub(crate) fn brace_comment(&mut self) -> Result<&'input [u8], PgnError> {
        let open = self.offset;
        let rest = self.input.get(open + 1..).unwrap_or_default();
        if let Some(index) = rest.iter().position(|&byte| byte == b'}') {
            self.offset = open + index + 2;
            Ok(rest.get(..index).unwrap_or_default())
        } else {
            self.offset = self.input.len();
            Err(PgnError::new(open, PgnErrorKind::UnterminatedComment))
        }
    }

    /// Reads a line comment, the cursor on its `;`, and returns the bytes after it up to its line's end, without the line feed and a carriage return before it (PGN standard, section 5).
    pub(crate) fn line_comment(&mut self) -> &'input [u8] {
        let start = self.offset + 1;
        let end = self.line_end(start);
        self.offset = end;
        let text = self.slice(start, end);
        text.strip_suffix(b"\r").unwrap_or(text)
    }

    /// Reads a tag pair, the cursor on its `[` (PGN standard, section 8.1): `[`, a name, a quoted value, `]`, with spaces or tabs between them or none.
    pub(crate) fn tag(&mut self) -> Result<Tag<'input>, PgnError> {
        let open = self.offset;
        let name_start = self.after_spaces(open + 1);
        let mut cursor = name_start;
        while self.input.get(cursor).copied().is_some_and(is_symbol) {
            cursor += 1;
        }
        let name_end = cursor;
        cursor = self.after_spaces(cursor);
        if name_end == name_start || self.input.get(cursor) != Some(&b'"') {
            return Err(self.malformed_tag(open, cursor));
        }
        let quote = cursor;
        cursor += 1;
        loop {
            match self.input.get(cursor) {
                Some(b'"') => break,
                None | Some(b'\n' | b'\r') => {
                    self.offset = cursor;
                    return Err(PgnError::new(quote, PgnErrorKind::UnterminatedTagValue));
                }
                Some(b'\\') if !matches!(self.input.get(cursor + 1), None | Some(b'\n' | b'\r')) => cursor += 2,
                Some(_) => cursor += 1,
            }
        }
        let value_end = cursor;
        cursor = self.after_spaces(cursor + 1);
        if self.input.get(cursor) != Some(&b']') {
            return Err(self.malformed_tag(open, cursor));
        }
        self.offset = cursor + 1;
        Ok((self.slice(name_start, name_end), self.slice(quote + 1, value_end)))
    }

    /// The error of a malformed tag opened at `open`, the cursor moved past the next `]` from `fault` on, or to the end of its line.
    fn malformed_tag(&mut self, open: usize, fault: usize) -> PgnError {
        let rest = self.input.get(fault..).unwrap_or_default();
        self.offset = match rest.iter().position(|&byte| byte == b']' || byte == b'\n') {
            Some(index) if rest.get(index) == Some(&b']') => fault + index + 1,
            Some(index) => fault + index,
            None => self.input.len(),
        };
        PgnError::new(open, PgnErrorKind::MalformedTag)
    }

    /// Reads a word of the movetext: every byte up to whitespace or the start of another token, or a byte such as a stray `}` alone, so that a word is never empty.
    pub(crate) fn word(&mut self) -> &'input [u8] {
        let start = self.offset;
        let mut end = start + 1;
        if !self.peek().is_some_and(ends_word) {
            while self.input.get(end).is_some_and(|&byte| !ends_word(byte)) {
                end += 1;
            }
        }
        self.offset = end.min(self.input.len());
        self.slice(start, self.offset)
    }

    /// Reads a NAG, the cursor on its `$`: the `$` and the digits after it, which it returns.
    pub(crate) fn nag(&mut self) -> &'input [u8] {
        let digits = self.offset + 1;
        let mut end = digits;
        while self.input.get(end).is_some_and(u8::is_ascii_digit) {
            end += 1;
        }
        self.offset = end.min(self.input.len());
        self.slice(digits, self.offset)
    }
}

#[cfg(test)]
mod tests {
    use super::Cursor;
    use crate::PgnErrorKind;

    /// Section 7's symbol bytes in a tag's name; anything else ends it.
    #[test]
    fn a_tag_name_is_a_symbol() {
        let mut cursor = Cursor::new(b"[A_b+#=:-9 \"v\"]", 0);
        assert_eq!(cursor.tag(), Ok((&b"A_b+#=:-9"[..], &b"v"[..])));
        let mut cursor = Cursor::new(b"[A.b \"v\"]", 0);
        assert_eq!(
            cursor.tag().map_err(crate::PgnError::kind),
            Err(PgnErrorKind::MalformedTag)
        );
    }

    /// A backslash escapes the byte after it, but not a line's end.
    #[test]
    fn a_backslash_escapes_the_next_byte_of_a_value() {
        let mut cursor = Cursor::new(b"[A \"\\\\\"]", 0);
        assert_eq!(cursor.tag(), Ok((&b"A"[..], &b"\\\\"[..])));
        let mut cursor = Cursor::new(b"[A \"x\\\n\"]", 0);
        assert_eq!(
            cursor.tag().map_err(crate::PgnError::kind),
            Err(PgnErrorKind::UnterminatedTagValue)
        );
        assert_eq!(cursor.offset(), 6);
    }

    /// A word takes at least one byte, so the reader always advances.
    #[test]
    fn a_word_takes_at_least_one_byte() {
        let mut cursor = Cursor::new(b"}e4{", 0);
        assert_eq!(cursor.word(), b"}");
        assert_eq!(cursor.word(), b"e4");
        let mut cursor = Cursor::new(b"$12e4", 0);
        assert_eq!(cursor.nag(), b"12");
        assert_eq!(cursor.offset(), 3);
    }

    /// A comment's bytes, and the cursor after it.
    #[test]
    fn comments_end_at_their_brace_or_line() {
        let mut cursor = Cursor::new(b"{a}b", 0);
        assert_eq!(cursor.brace_comment(), Ok(&b"a"[..]));
        assert_eq!(cursor.offset(), 3);
        let mut cursor = Cursor::new(b";a\r\nb", 0);
        assert_eq!(cursor.line_comment(), b"a");
        assert_eq!(cursor.offset(), 3);
    }

    /// A `%` escapes its line only in the first column, the first line starting past a byte-order mark.
    #[test]
    fn a_percent_sign_escapes_a_line_from_its_first_column() {
        let mut cursor = Cursor::new(b"\xEF\xBB\xBF%a\n %b", 3);
        cursor.skip_blanks();
        assert_eq!(cursor.peek(), Some(b'%'));
        assert_eq!(cursor.offset(), 7);
    }
}
