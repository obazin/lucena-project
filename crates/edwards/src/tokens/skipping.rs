//! The movetext a visitor skips, passed over to find where its game ends.
//!
//! Its moves, move numbers and NAGs are never split into words: one scan goes from a byte that may matter to the next, so a program that reads the tags of many games and the moves of a few pays little for the others.

use super::{Cursor, ends_word};
use crate::{GameResult, movetext};

#[cfg(all(
    feature = "neon",
    target_arch = "aarch64",
    target_feature = "neon",
    target_endian = "little"
))]
mod neon;

/// Whether each byte may matter in a skipped movetext: the first byte of a comment, a parenthesis, a `[`, which may open the next game's tags, a `*`, the `-` every other result holds, a `%`, which may escape its line, and the first byte of a byte-order mark, which ends the word before it: past it, each `-` would send the scan back over the marks before.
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

/// The size of the blocks a skipped movetext is tested in: a vector of 128 bits, which every `x86-64` and every `AArch64` processor has.
const BLOCK: usize = 16;

/// Whether a byte of `block` may matter, as [`MAY_MATTER`] says of each: compared with the nine bytes and not looked up, and counted in a `u8` and not a `bool`, so that the compiler tests the whole block at once.
#[inline]
fn any_may_matter(block: &[u8; BLOCK]) -> bool {
    let found = block.iter().fold(0, |found, &byte| {
        found
            | u8::from(byte & 0xFE == b'(')
            | u8::from(byte | 0x20 == b'{')
            | u8::from(byte == b';')
            | u8::from(byte == b'*')
            | u8::from(byte == b'-')
            | u8::from(byte == b'%')
            | u8::from(byte == 0xEF)
    });
    found != 0
}

/// The number of bytes tested one by one before the first block, so that a movetext full of comments or variations, where the next byte that may matter is near, costs no block for each.
const NEAR: usize = 8;

/// The index of the first byte of `rest` that may matter, or its length: the first bytes tested one by one, then whole blocks passed as long as nothing in them may matter, then the bytes from there on one by one. With the feature `neon`, on `AArch64`, larger blocks are scanned before (`neon::scan`).
#[inline]
fn next_that_may_matter(rest: &[u8]) -> usize {
    let mut passed = 0;
    while passed < NEAR {
        match rest.get(passed) {
            Some(&byte) if !MAY_MATTER[byte as usize] => passed += 1,
            _ => return passed,
        }
    }
    #[cfg(all(
        feature = "neon",
        target_arch = "aarch64",
        target_feature = "neon",
        target_endian = "little"
    ))]
    match neon::scan(rest, passed) {
        core::ops::ControlFlow::Break(found) => return found,
        core::ops::ControlFlow::Continue(tested) => passed = tested,
    }
    while let Some(block) = rest.get(passed..).and_then(<[u8]>::first_chunk::<BLOCK>)
        && !any_may_matter(block)
    {
        passed += block.len();
    }
    let left = rest.get(passed..).unwrap_or_default();
    let index = left.iter().position(|&byte| MAY_MATTER[byte as usize]);
    index.map_or(rest.len(), |index| passed + index)
}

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
        let passed = next_that_may_matter(rest);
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
    use super::{BLOCK, MAY_MATTER, any_may_matter, next_that_may_matter};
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

    /// A block is tested as its bytes are one by one: every byte value, at every place of a block of moves.
    #[test]
    fn a_block_is_tested_as_its_bytes_are() {
        for byte in 0..=u8::MAX {
            for index in 0..BLOCK {
                let mut block = *b"Nf3 Nc6 2. bxc8=";
                block[index] = byte;
                assert_eq!(
                    any_may_matter(&block),
                    MAY_MATTER[usize::from(byte)],
                    "{byte:#04x} at {index}"
                );
            }
        }
    }

    /// The scan finds the byte a search one by one finds: every byte value, at every place of the first bytes, of the blocks and of what is left after them, the input ending there or going on.
    #[test]
    fn the_scan_finds_what_a_search_one_by_one_finds() {
        for byte in 0..=u8::MAX {
            for offset in 0..=150 {
                for after in [0, 7, 80] {
                    let mut input = moves(offset);
                    input.push(byte);
                    input.extend(moves(after));
                    let expected = input.iter().position(|&byte| MAY_MATTER[usize::from(byte)]);
                    assert_eq!(
                        next_that_may_matter(&input),
                        expected.unwrap_or(input.len()),
                        "{byte:#04x} at {offset}, {after} bytes after it"
                    );
                }
            }
        }
    }

    /// Each byte that may matter stops the scan where it stands, at any place of a block and whatever follows it.
    #[test]
    fn a_byte_that_may_matter_stops_the_scan_at_any_offset() {
        for byte in STOPS {
            for offset in 0..=150 {
                let mut input = moves_then(offset, byte);
                assert_eq!(stop(&input), offset, "{}", input.escape_ascii());
                input.extend(moves(80));
                assert_eq!(stop(&input), offset, "{}", input.escape_ascii());
            }
        }
    }

    /// Of two bytes that may matter, the first stops the scan, wherever they stand.
    #[test]
    fn the_first_of_two_bytes_stops_the_scan() {
        for first in STOPS {
            for second in STOPS {
                for offset in 0..=80 {
                    for distance in 0..=16 {
                        let mut input = moves_then(offset, first);
                        input.extend(moves(distance));
                        input.push(second);
                        input.extend(moves(70));
                        assert_eq!(stop(&input), offset, "{}", input.escape_ascii());
                    }
                }
            }
        }
    }

    /// Moves alone are passed to the input's end, whatever their length.
    #[test]
    fn moves_alone_are_passed_to_the_end() {
        for length in 0..=150 {
            assert_eq!(stop(&moves(length)), length);
        }
    }

    /// From a `-` inside a word, the scan goes back to the word's start, or to the `$` of the NAG its digits belong to, across any number of blocks.
    #[test]
    fn a_dash_gives_the_start_of_its_word() {
        for offset in 1..=80 {
            for length in 1..=80 {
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
