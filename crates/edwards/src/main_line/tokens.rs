//! The tokens of a movetext's main line: what the definition of the main line counts as a move, a result, or text to pass over.

/// One significant token of the main line.
pub(super) enum Token<'a> {
    /// A token that should be a move.
    Move(&'a [u8]),
    /// A result token: the game ends here.
    End,
    /// Something that is not part of PGN movetext.
    Unreadable(&'a [u8]),
}

/// Iterator over the main line's tokens: comments, variations, NAGs,
/// annotation marks, move numbers and `e.p.` are skipped; everything else
/// is reported.
pub(super) struct Tokens<'a> {
    bytes: &'a [u8],
    position: usize,
    finished: bool,
}

impl<'a> Tokens<'a> {
    /// The tokens of `game` from `movetext` on. What stands before it says whether it starts a line.
    pub(super) fn new(game: &'a [u8], movetext: usize) -> Tokens<'a> {
        Tokens {
            bytes: game,
            position: movetext,
            finished: false,
        }
    }

    fn at_line_start(&self) -> bool {
        self.position == 0 || matches!(self.bytes[self.position - 1], b'\n' | b'\r')
    }

    /// Moves past the next `byte`; false if there is none.
    fn skip_past(&mut self, byte: u8) -> bool {
        if let Some(offset) = self.bytes[self.position..]
            .iter()
            .position(|&candidate| candidate == byte)
        {
            self.position += offset + 1;
            true
        } else {
            self.position = self.bytes.len();
            false
        }
    }

    /// Moves past the end of the line, a bare `\r` counting as one.
    fn skip_line(&mut self) {
        match self.bytes[self.position..]
            .iter()
            .position(|&candidate| candidate == b'\n' || candidate == b'\r')
        {
            Some(offset) => self.position += offset + 1,
            None => self.position = self.bytes.len(),
        }
    }

    /// Skips a variation, the opening parenthesis already consumed.
    fn skip_variation(&mut self) -> bool {
        let mut depth = 1usize;
        while self.position < self.bytes.len() {
            if self.bytes[self.position] == b'%' && self.at_line_start() {
                self.skip_line();
                continue;
            }
            let byte = self.bytes[self.position];
            self.position += 1;
            match byte {
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        return true;
                    }
                }
                b'{' => {
                    if !self.skip_past(b'}') {
                        return false;
                    }
                }
                b';' => self.skip_line(),
                _ => {}
            }
        }
        false
    }

    /// Passes what `byte` opens at the current position: a comment, a variation or a NAG. Answers the token to report when it is not closed, has no number, or closes what was never opened.
    fn pass_mark(&mut self, byte: u8) -> Option<Token<'a>> {
        let start = self.position;
        self.position += 1;
        let closed = match byte {
            b'{' => self.skip_past(b'}'),
            b'(' => self.skip_variation(),
            b';' => {
                self.skip_line();
                true
            }
            b'$' => return self.pass_nag_number(start),
            _ => false,
        };
        if closed {
            None
        } else {
            Some(Token::Unreadable(&self.bytes[start..=start]))
        }
    }

    /// Passes the digits of a NAG whose `$` stands at `start`; a `$` without a digit is reported.
    fn pass_nag_number(&mut self, start: usize) -> Option<Token<'a>> {
        let digits = self.bytes[self.position..]
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .count();
        self.position += digits;
        (digits == 0).then(|| Token::Unreadable(&self.bytes[start..self.position]))
    }

    /// Reads the word at the current position, up to the next blank or mark: a move or a result to report, or `None` for a move number, an annotation or an evaluation sign.
    fn read_word(&mut self) -> Option<Token<'a>> {
        let start = self.position;
        while self.position < self.bytes.len() && !is_token_end(self.bytes[self.position]) {
            self.position += 1;
        }
        match classify(&self.bytes[start..self.position]) {
            Classified::Skip => None,
            Classified::End => Some(Token::End),
            Classified::Move(text) => Some(Token::Move(text)),
        }
    }
}

fn is_token_end(byte: u8) -> bool {
    byte.is_ascii_whitespace() || matches!(byte, b'{' | b'}' | b'(' | b')' | b';' | b'$')
}

impl<'a> Iterator for Tokens<'a> {
    type Item = Token<'a>;

    fn next(&mut self) -> Option<Token<'a>> {
        if self.finished {
            return None;
        }
        loop {
            let byte = *self.bytes.get(self.position)?;
            if byte.is_ascii_whitespace() {
                self.position += 1;
                continue;
            }
            if byte == b'%' && self.at_line_start() {
                self.skip_line();
                continue;
            }
            let token = if is_token_end(byte) {
                self.pass_mark(byte)
            } else {
                self.read_word()
            };
            match token {
                Some(Token::Move(text)) => return Some(Token::Move(text)),
                Some(last) => {
                    self.finished = true;
                    return Some(last);
                }
                None => {}
            }
        }
    }
}

enum Classified<'a> {
    Skip,
    End,
    Move(&'a [u8]),
}

/// Sorts a raw token into result, move number, annotation or move. A move
/// number glued to its move (`12.e4`, `12...Nf3`) yields the move, and so do
/// several, passed over one after the other.
fn classify(token: &[u8]) -> Classified<'_> {
    let mut token = token;
    loop {
        if matches!(token, b"1-0" | b"0-1" | b"1/2-1/2" | b"*") || token == "½-½".as_bytes() {
            return Classified::End;
        }
        if token == b"e.p."
            || (!token.is_empty() && move_number_dots(token) == token.len())
            || token.iter().all(|byte| matches!(byte, b'!' | b'?' | b'+' | b'#'))
            || is_evaluation_sign(token)
        {
            return Classified::Skip;
        }
        let digits = token.iter().take_while(|byte| byte.is_ascii_digit()).count();
        let after_digits = &token[digits..];
        let dots = move_number_dots(after_digits);
        if digits == 0 || (dots == 0 && !after_digits.is_empty()) {
            return Classified::Move(token);
        }
        token = &after_digits[dots..];
        if token.is_empty() {
            return Classified::Skip;
        }
    }
}

/// Evaluation signs written as text after a move (`+/-`, `=`, `∞`, …), as
/// some sources do instead of NAGs. En dashes and minus signs count as
/// hyphens. `--` is not one: it is a null move.
fn is_evaluation_sign(token: &[u8]) -> bool {
    /// The bytes of the longest sign, three characters of up to three bytes each: a longer token is none, and is not copied to find out.
    const LONGEST_SIGN: usize = 9;
    const SIGNS: [&str; 20] = [
        "+-", "-+", "+--", "--+", "+/-", "-/+", "+/=", "=/+", "+=", "=+", "=", "∞", "=/∞", "∞/=", "±", "∓", "⩲", "⩱",
        "+-+", "-+-",
    ];
    if token.len() > LONGEST_SIGN {
        return false;
    }
    let text = String::from_utf8_lossy(token).replace(['–', '−'], "-");
    SIGNS.contains(&text.as_str())
}

/// Length of the leading run of `.` and `…` after a move number.
fn move_number_dots(bytes: &[u8]) -> usize {
    let ellipsis = "…".as_bytes();
    let mut length = 0;
    loop {
        if bytes[length..].starts_with(b".") {
            length += 1;
        } else if bytes[length..].starts_with(ellipsis) {
            length += ellipsis.len();
        } else {
            return length;
        }
    }
}
