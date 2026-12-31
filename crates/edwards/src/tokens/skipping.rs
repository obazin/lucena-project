//! The movetext a visitor skips, passed over to find where its game ends.
//!
//! Its moves, move numbers and NAGs are never split into words: one scan goes from a byte that may matter to the next, so a program that reads the tags of many games and the moves of a few pays little for the others.

use super::{Cursor, ends_word};
use crate::{GameResult, movetext};

/// Whether each byte may matter in a skipped movetext: the first byte of a comment, a parenthesis, a `[`, which may open the next game's tags, a `*`, the `-` every other result holds, a `%`, which may escape its line, and the first byte of a byte-order mark, which ends the word before it.
const MAY_MATTER: [bool; 256] = {
    let mut may_matter = [false; 256];
    let mut byte: u8 = 0;
    loop {
        may_matter[byte as usize] = matches!(byte, b'{' | b';' | b'(' | b')' | b'[' | b'*' | b'-' | b'%' | 0xEF);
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

#[cfg(test)]
mod tests {
    use crate::tokens::Cursor;

    /// The bytes that may matter in a skipped movetext, each standing for its token (PGN standard, sections 5 to 8), and the first byte of a byte-order mark.
    const STOPS: [u8; 9] = *b"{;()[*-%\xEF";

    /// The first `length` bytes of a run of moves, none of which may matter.
    fn moves(length: usize) -> Vec<u8> {
        b"1. Nf3 Nc6 2. bxc8=Q+ e5 $14 "
            .iter()
            .copied()
            .cycle()
            .take(length)
            .collect()
    }

    /// Where a cursor on the first byte of `input` stops once it has skipped the moves.
    fn stop(input: &[u8]) -> usize {
        let mut cursor = Cursor::new(input, 0);
        cursor.skip_moves();
        cursor.offset()
    }

    /// A run of moves up to `offset`, its last byte a space so that no word is open, then `byte`.
    fn moves_then(offset: usize, byte: u8) -> Vec<u8> {
        let mut input = moves(offset);
        if let Some(last) = input.last_mut() {
            *last = b' ';
        }
        input.push(byte);
        input
    }

    /// Each byte that may matter stops the scan where it stands, at any place of a block and whatever follows it.
    #[test]
    fn a_byte_that_may_matter_stops_the_scan_at_any_offset() {
        for byte in STOPS {
            for offset in 0..=48 {
                let mut input = moves_then(offset, byte);
                assert_eq!(stop(&input), offset, "{}", input.escape_ascii());
                input.extend(moves(40));
                assert_eq!(stop(&input), offset, "{}", input.escape_ascii());
            }
        }
    }

    /// Of two bytes that may matter, the first stops the scan, wherever they stand.
    #[test]
    fn the_first_of_two_bytes_stops_the_scan() {
        for first in STOPS {
            for second in STOPS {
                for offset in 0..=32 {
                    for distance in 0..=16 {
                        let mut input = moves_then(offset, first);
                        input.extend(moves(distance));
                        input.push(second);
                        input.extend(moves(20));
                        assert_eq!(stop(&input), offset, "{}", input.escape_ascii());
                    }
                }
            }
        }
    }

    /// Moves alone are passed to the input's end, whatever their length.
    #[test]
    fn moves_alone_are_passed_to_the_end() {
        for length in 0..=48 {
            assert_eq!(stop(&moves(length)), length);
        }
    }

    /// From a `-` inside a word, the scan goes back to the word's start, or to the `$` of the NAG its digits belong to, across any number of blocks.
    #[test]
    fn a_dash_gives_the_start_of_its_word() {
        for offset in 1..=48 {
            for length in 1..=40 {
                for (opening, back) in [(b' ', 0), (b'$', 1)] {
                    let mut input = moves(offset);
                    input[offset - 1] = opening;
                    input.extend(vec![b'1'; length]);
                    input.extend_from_slice(b"-0 e4");
                    assert_eq!(stop(&input), offset - back, "{}", input.escape_ascii());
                }
            }
        }
    }
}
