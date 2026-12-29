//! The tokens of PGN (PGN standard, section 7), read from a byte slice in place.
//!
//! A [`Cursor`] walks the input: it skips whitespace and hands out tags and words as slices of it. It never indexes out of bounds, so no input makes it panic, and every token it reads takes at least one byte, so the reader always advances.

use crate::{PgnError, PgnErrorKind};

mod skipping;

/// A place in the input.
#[derive(Clone, Debug)]
pub(crate) struct Cursor<'input> {
    input: &'input [u8],
    /// Where the input's first line starts, past a byte-order mark.
    start: usize,
    offset: usize,
}

/// The byte-order mark of UTF-8, skipped at the start of the input and of a line.
pub(crate) const BYTE_ORDER_MARK: [u8; 3] = [0xEF, 0xBB, 0xBF];

/// A tag pair's name and raw value.
pub(crate) type Tag<'input> = (&'input [u8], &'input [u8]);

/// The class of a byte whitespace between tokens is: space, tab, line feed, carriage return, vertical tab, form feed, and Ctrl-Z, which old DOS archives end with.
const WHITESPACE: u8 = 1;

/// The class of a byte that ends a word of the movetext: whitespace, or a byte starting a token of its own, `*`, `]`, `<` and `>` among them (PGN standard, section 7).
const ENDS_WORD: u8 = 1 << 1;

/// The class of a byte a word's scan stops at to look closer: one ending the word, or the first byte of a byte-order mark, which ends it when the mark is whole.
const STOPS_WORD: u8 = 1 << 2;

/// The class of a byte of a symbol, such as a tag's name: a letter, a digit, `_`, `+`, `#`, `=`, `:` or `-` (PGN standard, section 7).
const SYMBOL: u8 = 1 << 3;

/// The classes of each byte, one bit each, so that a scan tests a byte with one load from a table of 256 bytes.
const CLASSES: [u8; 256] = {
    let mut classes = [0; 256];
    let mut byte: u8 = 0;
    loop {
        let whitespace = matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0B | 0x0C | 0x1A);
        let ends_word = whitespace
            || matches!(
                byte,
                b'{' | b'}' | b'(' | b')' | b'[' | b']' | b'<' | b'>' | b'*' | b';' | b'$'
            );
        let symbol = byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'+' | b'#' | b'=' | b':' | b'-');
        let mut class = 0;
        if whitespace {
            class |= WHITESPACE;
        }
        if ends_word {
            class |= ENDS_WORD | STOPS_WORD;
        }
        if byte == BYTE_ORDER_MARK[0] {
            class |= STOPS_WORD;
        }
        if symbol {
            class |= SYMBOL;
        }
        classes[byte as usize] = class;
        if byte == u8::MAX {
            break classes;
        }
        byte += 1;
    }
};

/// Whether `byte` is of `class`, one of the bits of [`CLASSES`].
const fn is(byte: u8, class: u8) -> bool {
    CLASSES[byte as usize] & class != 0
}

/// Whether `byte` is whitespace between tokens.
const fn is_whitespace(byte: u8) -> bool {
    is(byte, WHITESPACE)
}

/// Whether `byte` is a byte of a symbol.
const fn is_symbol(byte: u8) -> bool {
    is(byte, SYMBOL)
}

/// Whether `byte` ends a word of the movetext.
const fn ends_word(byte: u8) -> bool {
    is(byte, ENDS_WORD)
}

/// Whether `byte` ends or escapes a tag's value: a quote, a backslash or a line feed.
const fn stops_value(byte: u8) -> bool {
    matches!(byte, b'"' | b'\\' | b'\n')
}

/// The offset of the first byte from `from` on that ends or escapes a tag's value, or the input's end: eight bytes at a time, each word of eight tested for the three bytes at once, then the last bytes one by one.
#[inline]
fn value_stop(input: &[u8], from: usize) -> usize {
    const ONES: u64 = u64::from_le_bytes([0x01; 8]);
    const HIGHS: u64 = u64::from_le_bytes([0x80; 8]);
    /// The high bit of each zero byte of `word`, and maybe of bytes above one; the lowest is always a zero byte's.
    const fn zero_bytes(word: u64) -> u64 {
        word.wrapping_sub(ONES) & !word & HIGHS
    }
    let mut cursor = from;
    while let Some(chunk) = input.get(cursor..).and_then(<[u8]>::first_chunk::<8>) {
        let word = u64::from_le_bytes(*chunk);
        let stops = zero_bytes(word ^ (ONES * u64::from(b'"')))
            | zero_bytes(word ^ (ONES * u64::from(b'\\')))
            | zero_bytes(word ^ (ONES * u64::from(b'\n')));
        if stops != 0 {
            return cursor + (stops.trailing_zeros() / 8) as usize;
        }
        cursor += 8;
    }
    while input.get(cursor).is_some_and(|&byte| !stops_value(byte)) {
        cursor += 1;
    }
    cursor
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

    /// Moves the cursor back to `offset`, where a token it has read starts, so that the token is read again.
    pub(crate) const fn rewind(&mut self, offset: usize) {
        self.offset = offset;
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

    /// Whether a byte-order mark starts at `at`.
    fn mark_at(&self, at: usize) -> bool {
        self.input
            .get(at..)
            .is_some_and(|rest| rest.starts_with(&BYTE_ORDER_MARK))
    }

    /// Whether the cursor is in the first column of a line, a byte-order mark starting the line before it.
    fn at_line_start(&self) -> bool {
        let mark = self.offset.checked_sub(BYTE_ORDER_MARK.len());
        let column = match mark {
            Some(mark) if self.input.get(mark..self.offset) == Some(&BYTE_ORDER_MARK[..]) => mark,
            _ => self.offset,
        };
        self.offset == self.start
            || column == self.start
            || column.checked_sub(1).and_then(|previous| self.input.get(previous)) == Some(&b'\n')
    }

    /// Skips whitespace, the lines escaped by a `%` in their first column (PGN standard, section 6), and a byte-order mark between tokens, as files joined end to end hold.
    ///
    /// Inline, the scan of whitespace alone: a `%` or the first byte of a byte-order mark after it is left to [`Cursor::skip_any_blanks`].
    #[inline]
    pub(crate) fn skip_blanks(&mut self) {
        let mut offset = self.offset;
        while let Some(&byte) = self.input.get(offset) {
            if !is_whitespace(byte) {
                break;
            }
            offset += 1;
        }
        self.offset = offset;
        if let Some(b'%' | 0xEF) = self.input.get(offset) {
            self.skip_any_blanks();
        }
    }

    /// Skips blanks as [`Cursor::skip_blanks`] does, the lines a `%` escapes and the byte-order marks included.
    #[cold]
    #[inline(never)]
    fn skip_any_blanks(&mut self) {
        loop {
            let rest = self.input.get(self.offset..).unwrap_or_default();
            let blanks = rest.iter().position(|&byte| !is_whitespace(byte)).unwrap_or(rest.len());
            self.offset += blanks;
            match rest.get(blanks) {
                Some(b'%') if self.at_line_start() => self.offset = self.line_end(self.offset),
                Some(0xEF) if self.mark_at(self.offset) => {
                    self.offset += BYTE_ORDER_MARK.len();
                }
                _ => break,
            }
        }
    }

    /// Reads a brace comment, the cursor on its `{`, and returns the bytes between the braces (PGN standard, section 5): it ends at the first `}`, comments do not nest.
    ///
    /// A line opening a tag pair ends the comment as unterminated, even when a `}` comes later, the cursor left at that line, so that the games after a comment left open are read.
    pub(crate) fn brace_comment(&mut self) -> Result<&'input [u8], PgnError> {
        let open = self.offset;
        let mut cursor = open + 1;
        loop {
            let rest = self.input.get(cursor..).unwrap_or_default();
            let Some(index) = rest.iter().position(|&byte| byte == b'}' || byte == b'\n') else {
                self.offset = self.input.len();
                return Err(PgnError::new(open, PgnErrorKind::UnterminatedComment));
            };
            let found = cursor + index;
            if self.input.get(found) == Some(&b'}') {
                self.offset = found + 1;
                return Ok(self.slice(open + 1, found));
            }
            if self.opens_tag(found + 1) {
                self.offset = found;
                return Err(PgnError::new(open, PgnErrorKind::UnterminatedComment));
            }
            cursor = found + 1;
        }
    }

    /// Whether the token at the cursor is stray text after a tag that ended at `tag_end` on the same line, a tag pair opening the next line.
    pub(crate) fn strays_after_tag(&self, tag_end: usize) -> bool {
        let between = self.input.get(tag_end..self.offset).unwrap_or_default();
        !between.contains(&b'\n') && self.opens_tag(self.line_end(self.offset) + 1)
    }

    /// The last word of the cursor's line, up to its line feed: the bytes after the line's last whitespace.
    pub(crate) fn last_word_of_line(&self) -> &'input [u8] {
        let line = self.slice(self.offset, self.line_end(self.offset)).trim_ascii_end();
        let start = line
            .iter()
            .rposition(|&byte| is_whitespace(byte))
            .map_or(0, |space| space + 1);
        line.get(start..).unwrap_or_default()
    }

    /// Moves the cursor to the end of its line.
    pub(crate) fn skip_line(&mut self) {
        self.offset = self.line_end(self.offset);
    }

    /// Moves the cursor past stray text in a tag section: to the next comment or tag pair on its line, which are read as anywhere else, or to the line's end. A `[` opening no tag is part of the stray text.
    pub(crate) fn skip_stray_text(&mut self) {
        let end = self.line_end(self.offset);
        while self.offset < end {
            match self.input.get(self.offset) {
                Some(b'{' | b';') => break,
                Some(b'[') if self.opens_tag(self.offset) => break,
                _ => self.offset += 1,
            }
        }
    }

    /// Whether a tag pair opens at the cursor.
    pub(crate) fn at_tag(&self) -> bool {
        self.opens_tag(self.offset)
    }

    /// A cursor past the comments and blanks from this one on, at the next other token or the input's end, and whether each of those comments is closed. This cursor does not move.
    pub(crate) fn past_comments(&self) -> (Cursor<'input>, bool) {
        let mut lookahead = self.clone();
        let mut closed = true;
        loop {
            lookahead.skip_blanks();
            match lookahead.peek() {
                Some(b'{') => closed &= lookahead.brace_comment().is_ok(),
                Some(b';') => {
                    lookahead.line_comment();
                }
                _ => return (lookahead, closed),
            }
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

    /// Whether a tag pair opens at `from`: `[`, a name starting with a letter, then a quote, spaces or tabs allowed before each, and a byte-order mark before the `[`, as a file joined to the one before holds. A comment's command such as `[%clk 0:01]` opens none, nor a stray `[` in the movetext.
    fn opens_tag(&self, from: usize) -> bool {
        let marked = self
            .input
            .get(from..)
            .is_some_and(|rest| rest.starts_with(&BYTE_ORDER_MARK));
        let bracket = self.after_spaces(if marked { from + BYTE_ORDER_MARK.len() } else { from });
        let name = self.after_spaces(bracket + 1);
        if self.input.get(bracket) != Some(&b'[') || !self.input.get(name).is_some_and(u8::is_ascii_alphabetic) {
            return false;
        }
        let mut cursor = name;
        while self.input.get(cursor).copied().is_some_and(is_symbol) {
            cursor += 1;
        }
        self.input.get(self.after_spaces(cursor)) == Some(&b'"')
    }

    /// Whether the line starting at `from` is blank: spaces, tabs and a carriage return at most before its line feed or the input's end.
    fn is_blank_line(&self, from: usize) -> bool {
        let mut cursor = from;
        while matches!(self.input.get(cursor), Some(b' ' | b'\t' | b'\r')) {
            cursor += 1;
        }
        matches!(self.input.get(cursor), None | Some(b'\n'))
    }

    /// Reads a tag pair, the cursor on its `[` (PGN standard, section 8.1): `[`, a name starting with a letter, a quoted value, `]`, with spaces or tabs between them or none.
    ///
    /// Read leniently, the value ends at the first quote followed by the tag's `]`, so that quotes inside it need no escape, and it may run over lines when that quote is the first one on them and comes before a blank line or a line starting with `[` (section 7 allows neither). Else the value is unterminated, the cursor left at its first line's end, and a tag whose value closes on its first line with no `]` after it is malformed, the cursor left at that line's end. An escaped byte is skipped over, never unescaped.
    pub(crate) fn tag(&mut self) -> Result<Tag<'input>, PgnError> {
        let open = self.offset;
        let name_start = self.after_spaces(open + 1);
        let mut cursor = name_start;
        while self.input.get(cursor).copied().is_some_and(is_symbol) {
            cursor += 1;
        }
        let name_end = cursor;
        cursor = self.after_spaces(cursor);
        let named = self.input.get(name_start).is_some_and(u8::is_ascii_alphabetic);
        if !named || self.input.get(cursor) != Some(&b'"') {
            return Err(self.malformed_tag(open, cursor));
        }
        let quote = cursor;
        let end = self.tag_value(open, quote)?;
        Ok((self.slice(name_start, name_end), self.slice(quote + 1, end)))
    }

    /// Reads a tag's value from its opening `quote`, the tag opened at `open`, as [`Cursor::tag`] does: the offset of its closing quote, the cursor moved past the tag's `]`, or the tag's fault.
    #[inline]
    fn tag_value(&mut self, open: usize, quote: usize) -> Result<usize, PgnError> {
        let mut closed = false;
        let mut first_line_end = None;
        let mut cursor = quote + 1;
        loop {
            cursor = value_stop(self.input, cursor);
            match self.input.get(cursor) {
                Some(b'"') => {
                    let bracket = self.after_spaces(cursor + 1);
                    if self.input.get(bracket) == Some(&b']') {
                        self.offset = bracket + 1;
                        return Ok(cursor);
                    }
                    if first_line_end.is_some() {
                        // A quote past the first line closes nothing: the value is left open.
                        break;
                    }
                    closed = true;
                    cursor += 1;
                }
                Some(b'\\') if self.input.get(cursor + 1).is_some_and(|&byte| byte != b'\n') => cursor += 2,
                Some(b'\n') if closed => break,
                Some(b'\n') => {
                    first_line_end.get_or_insert(cursor);
                    if self.input.get(self.after_spaces(cursor + 1)) == Some(&b'[') || self.is_blank_line(cursor + 1) {
                        break;
                    }
                    cursor += 1;
                }
                None => break,
                Some(_) => cursor += 1,
            }
        }
        if closed {
            self.offset = cursor;
            Err(PgnError::new(open, PgnErrorKind::MalformedTag))
        } else {
            self.offset = first_line_end.unwrap_or(cursor);
            Err(PgnError::new(quote, PgnErrorKind::UnterminatedTagValue))
        }
    }

    /// The error of a malformed tag opened at `open`, the cursor moved past the tag's `]`, the first from `fault` on outside quotes, or to a tag pair opening before it on the line, or to the end of its line.
    fn malformed_tag(&mut self, open: usize, fault: usize) -> PgnError {
        let mut cursor = fault;
        let mut quoted = false;
        self.offset = loop {
            match self.input.get(cursor) {
                None => break self.input.len(),
                Some(b'\n') => break cursor,
                Some(b']') if !quoted => break cursor + 1,
                Some(b'[') if !quoted && self.opens_tag(cursor) => break cursor,
                Some(b'"') => quoted = !quoted,
                Some(b'\\') if quoted && self.input.get(cursor + 1).is_some_and(|&byte| byte != b'\n') => cursor += 1,
                Some(_) => {}
            }
            cursor += 1;
        };
        PgnError::new(open, PgnErrorKind::MalformedTag)
    }

    /// Reads a word of the movetext: every byte up to whitespace or the start of another token, or a byte such as a stray `}` alone, so that a word is never empty. A `*` takes the run of `!` and `?` right after it, a glyph glued to the result; a byte-order mark ends a word, as files joined end to end hold.
    ///
    /// Inline, the scan of a word whose first byte neither is `*` nor ends a word, up to a byte ending it: any other word, and one reaching the first byte of a byte-order mark, is left to [`Cursor::any_word`].
    #[inline]
    pub(crate) fn word(&mut self) -> &'input [u8] {
        let start = self.offset;
        if self
            .input
            .get(start)
            .is_some_and(|&first| !is(first, STOPS_WORD) && first != b'*')
        {
            let mut end = start + 1;
            while let Some(&byte) = self.input.get(end) {
                if is(byte, STOPS_WORD) {
                    break;
                }
                end += 1;
            }
            if self.input.get(end) != Some(&BYTE_ORDER_MARK[0]) {
                self.offset = end;
                return self.slice(start, end);
            }
        }
        self.any_word()
    }

    /// Reads a word of any shape, as [`Cursor::word`] does.
    #[cold]
    #[inline(never)]
    fn any_word(&mut self) -> &'input [u8] {
        let start = self.offset;
        let mut end = start + 1;
        if self.peek() == Some(b'*') {
            while matches!(self.input.get(end), Some(b'!' | b'?')) {
                end += 1;
            }
        } else if !self.peek().is_some_and(ends_word) {
            loop {
                let rest = self.input.get(end..).unwrap_or_default();
                end += rest.iter().position(|&byte| is(byte, STOPS_WORD)).unwrap_or(rest.len());
                match self.input.get(end) {
                    // The first byte of a byte-order mark ends the word only when the mark is whole.
                    Some(&byte) if !ends_word(byte) && !self.mark_at(end) => end += 1,
                    _ => break,
                }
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

    /// The first byte ending or escaping a tag's value, as a scan one byte at a time finds it: every input of up to 6 bytes over the three bytes, bytes next to them in value and bytes with the high bit set, after 0 to 9 other bytes so that it falls anywhere in a word of eight; and inputs of up to 40 bytes with one stop or two, at every place.
    #[test]
    fn a_value_stops_at_the_first_quote_backslash_or_line_feed() {
        const ALPHABET: [u8; 8] = [b'"', b'\\', b'\n', b'#', b']', 0x0B, 0xA2, 0x00];
        fn check(input: &[u8]) {
            for from in 0..=input.len() {
                let expected = input
                    .iter()
                    .skip(from)
                    .position(|&byte| super::stops_value(byte))
                    .map_or(input.len(), |index| from + index);
                assert_eq!(
                    super::value_stop(input, from),
                    expected,
                    "{} from {from}",
                    input.escape_ascii()
                );
            }
        }
        let mut input = Vec::new();
        for padding in 0..=9 {
            for length in 0..=6_u32 {
                for index in 0..ALPHABET.len().pow(length) {
                    input.clear();
                    input.resize(padding, b'a');
                    let mut rest = index;
                    for _ in 0..length {
                        input.push(ALPHABET[rest % ALPHABET.len()]);
                        rest /= ALPHABET.len();
                    }
                    check(&input);
                }
            }
        }
        for length in 0..=40 {
            for first in 0..=length {
                for second in first..=length {
                    for stop in *b"\"\\\n" {
                        input.clear();
                        input.extend((0..length).map(|place| [0x21, 0x5C ^ 0x80, 0x0A ^ 0x01, b'a'][place % 4]));
                        if let Some(byte) = input.get_mut(first) {
                            *byte = stop;
                        }
                        if let Some(byte) = input.get_mut(second) {
                            *byte = b'"';
                        }
                        check(&input);
                    }
                }
            }
        }
    }

    /// Every input of up to 5 bytes over the bytes that end a word, start one, escape a line or make a byte-order mark: from each offset, the inline scans of blanks and words reach what the general ones reach.
    #[test]
    fn the_inline_scans_agree_with_the_general_ones() {
        const ALPHABET: [u8; 12] = [b'a', b'1', b' ', b'\n', b'%', b'*', b'!', b')', b'{', 0xEF, 0xBB, 0xBF];
        let mut input = Vec::new();
        let mut compared = 0_usize;
        for length in 0..=5_u32 {
            for index in 0..ALPHABET.len().pow(length) {
                input.clear();
                let mut rest = index;
                for _ in 0..length {
                    input.push(ALPHABET[rest % ALPHABET.len()]);
                    rest /= ALPHABET.len();
                }
                for offset in 0..input.len() {
                    let mut inline = Cursor::new(&input, 0);
                    inline.rewind(offset);
                    let mut general = inline.clone();
                    inline.skip_blanks();
                    general.skip_any_blanks();
                    assert_eq!(
                        inline.offset(),
                        general.offset(),
                        "blanks of {:?} from {offset}",
                        input.escape_ascii().to_string()
                    );
                    if inline.peek().is_none() {
                        continue;
                    }
                    let mut word_general = inline.clone();
                    assert_eq!(
                        inline.word(),
                        word_general.any_word(),
                        "word of {:?} from {offset}",
                        input.escape_ascii().to_string()
                    );
                    assert_eq!(inline.offset(), word_general.offset());
                    compared += 1;
                }
            }
        }
        assert!(compared > 1_000_000, "{compared} words compared");
    }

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

    /// A tag's name starts with a letter, as in `opens_tag` (PGN standard, section 8.1.1): a digit or symbol byte first makes the tag malformed.
    #[test]
    fn a_tag_name_starts_with_a_letter() {
        for input in [&b"[1abc \"x\"]"[..], b"[- \"x\"]", b"[_A \"x\"]"] {
            let mut cursor = Cursor::new(input, 0);
            assert_eq!(
                cursor.tag().map_err(crate::PgnError::kind),
                Err(PgnErrorKind::MalformedTag)
            );
        }
    }

    /// A backslash escapes the byte after it, but not a line feed, which the value then holds; a blank line ends a value left open.
    #[test]
    fn a_backslash_escapes_the_next_byte_of_a_value() {
        let mut cursor = Cursor::new(b"[A \"\\\\\"]", 0);
        assert_eq!(cursor.tag(), Ok((&b"A"[..], &b"\\\\"[..])));
        let mut cursor = Cursor::new(b"[A \"x\\\n\"]", 0);
        assert_eq!(cursor.tag(), Ok((&b"A"[..], &b"x\\\n"[..])));
        let mut cursor = Cursor::new(b"[A \"x\\\n\n\"]", 0);
        assert_eq!(
            cursor.tag().map_err(crate::PgnError::kind),
            Err(PgnErrorKind::UnterminatedTagValue)
        );
        assert_eq!(cursor.offset(), 6);
    }

    /// `*`, `]`, `<` and `>` are tokens of their own (PGN standard, section 7), ending the word before them.
    #[test]
    fn self_terminating_bytes_end_a_word() {
        let mut cursor = Cursor::new(b"e5*]<>", 0);
        assert_eq!(cursor.word(), b"e5");
        for byte in [b"*", b"]", b"<", b">"] {
            assert_eq!(cursor.word(), byte);
        }
    }

    /// A `*` ends a word by itself, but takes the glyph glued to it.
    #[test]
    fn a_star_takes_its_glyph() {
        let mut cursor = Cursor::new(b"*?!e4 *", 0);
        assert_eq!(cursor.word(), b"*?!");
        assert_eq!(cursor.word(), b"e4");
        cursor.skip_blanks();
        assert_eq!(cursor.word(), b"*");
    }

    /// A byte-order mark glued to a word ends it.
    #[test]
    fn a_byte_order_mark_ends_a_word() {
        let mut cursor = Cursor::new(b"1-0\xEF\xBB\xBF[", 0);
        assert_eq!(cursor.word(), b"1-0");
        cursor.skip_blanks();
        assert_eq!(cursor.peek(), Some(b'['));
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
