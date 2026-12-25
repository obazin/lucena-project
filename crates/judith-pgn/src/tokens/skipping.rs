//! The movetext a visitor skips, passed over to find where its game ends.
//!
//! Its moves, move numbers and NAGs are never split into words: one scan goes from a byte that may matter to the next, so a program that reads the tags of many games and the moves of a few pays little for the others.

use super::{Cursor, ends_word};
use crate::{GameResult, movetext};

/// Whether each byte may matter in a skipped movetext: the first byte of a comment, a parenthesis, a `[`, which may open the next game's tags, a `*`, the `-` every other result holds, and a `%`, which may escape its line. A byte-order mark is passed over like a move: the token after it stops the scan by itself.
const MAY_MATTER: [bool; 256] = {
    let mut may_matter = [false; 256];
    let mut byte: u8 = 0;
    loop {
        may_matter[byte as usize] = matches!(byte, b'{' | b';' | b'(' | b')' | b'[' | b'*' | b'-' | b'%');
        if byte == u8::MAX {
            break may_matter;
        }
        byte += 1;
    }
};

impl Cursor<'_> {
    /// Moves the cursor from the first token of a movetext to the end of its game: past its result, or at the tag pair opening the next game's tags, or at the input's end. The game ends where it does when its movetext is read.
    ///
    /// Out of line, so that the loop reading the games that are not skipped keeps its speed.
    #[inline(never)]
    pub(crate) fn skip_movetext(&mut self) {
        let mut depth: usize = 0;
        loop {
            self.skip_moves();
            self.skip_blanks();
            match self.peek() {
                None => return,
                Some(b'[') if self.at_tag() => return,
                Some(b'{') => {
                    // A comment left open is a fault, skipped with the rest: the cursor is past it either way.
                    let _ = self.brace_comment();
                }
                Some(b';') => {
                    self.line_comment();
                }
                Some(b'(') => {
                    self.advance();
                    depth += 1;
                }
                Some(b')') => {
                    self.advance();
                    depth = depth.saturating_sub(1);
                }
                Some(b'$') => {
                    self.nag();
                }
                Some(_) => {
                    let word = self.word();
                    if depth == 0 && GameResult::from_token(movetext::unannotated(word)).is_some() {
                        return;
                    }
                }
            }
        }
    }

    /// Moves the cursor to the next byte that may matter, or to the input's end; from a `-`, back to the start of its word, which may be a result, or to the `$` of the NAG whose digits come before it, which are no part of a result.
    #[inline]
    fn skip_moves(&mut self) {
        let start = self.offset;
        let rest = self.input.get(start..).unwrap_or_default();
        let passed = rest
            .iter()
            .position(|&byte| MAY_MATTER[byte as usize])
            .unwrap_or(rest.len());
        self.offset = start + passed;
        if rest.get(passed) != Some(&b'-') {
            return;
        }
        let before = rest.get(..passed).unwrap_or_default();
        let word = before.iter().rposition(|&byte| ends_word(byte)).map_or(0, |index| {
            if before.get(index) == Some(&b'$') {
                index
            } else {
                index + 1
            }
        });
        self.offset = start + word;
    }
}
