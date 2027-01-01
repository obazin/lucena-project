//! The inputs the tests of boundaries read: the fixtures, inputs a search for tags would cut wrong, and their mutations from a fixed seed.

pub(crate) const FIXTURES: [&[u8]; 16] = [
    include_bytes!("../fixtures/sample.pgn"),
    include_bytes!("../../../edwards/tests/fixtures/adjacent-games.pgn"),
    include_bytes!("../../../edwards/tests/fixtures/byte-order-mark.pgn"),
    include_bytes!("../../../edwards/tests/fixtures/comments.pgn"),
    include_bytes!("../../../edwards/tests/fixtures/glyphs.pgn"),
    include_bytes!("../../../edwards/tests/fixtures/missing-result.pgn"),
    include_bytes!("../../../edwards/tests/fixtures/moves.pgn"),
    include_bytes!("../../../edwards/tests/fixtures/no-tags.pgn"),
    include_bytes!("../../../edwards/tests/fixtures/punctuation.pgn"),
    include_bytes!("../../../edwards/tests/fixtures/results.pgn"),
    include_bytes!("../../../edwards/tests/fixtures/tags.pgn"),
    include_bytes!("../../../edwards/tests/fixtures/variations.pgn"),
    include_bytes!("../../../edwards/tests/fixtures/errors/malformed-tag.pgn"),
    include_bytes!("../../../edwards/tests/fixtures/errors/unclosed-variation.pgn"),
    include_bytes!("../../../edwards/tests/fixtures/errors/unterminated-comment.pgn"),
    include_bytes!("../../../edwards/tests/fixtures/errors/unterminated-tag-value.pgn"),
];

/// Inputs whose boundaries a search for `[Event ` or a blank line misses.
pub(crate) const INPUTS: [&[u8]; 14] = [
    b"[Event \"A\"]\n\n1. e4 {see [Event \"X\"]} e5 *\n\n[Event \"B\"]\n\n1. d4 *\n",
    b"[Site \"s\"]\n[Event \"A\"]\n\n1. e4 *\n[Site \"t\"]\n[Event \"B\"]\n\n1. d4 *\n",
    b"[White \"a\"]\n\n1. e4 *\n\n[White \"b\"]\n\n1. d4 *\n",
    b"1. e4 e5 *\n\n1. d4 *\n",
    b"[Event \"A\"]\n1. e4 *\n[Event \"B\"] 1. d4 *",
    b"[Event \"A\"]\n{first\n\nsecond} 1. e4 *\n",
    b"[Event \"A\"]\n\n1. e4 { open\n\n[Event \"B\"]\n\n1. d4 *\n",
    b"[Event \"A\"]\n\n1. e4 { open",
    b"[Event \"A\"]\n\n0-1\n\n0-1\n\n[Event \"B\"]\n\n1. d4 *\n",
    b"stray\n[ Event \"A\"]\r\r1. e4 *\r\r[Event\t\"B\"]\r\r1. d4 *",
    b"\xEF\xBB\xBF[Event \"A\"]\n\n1. e4 *\n\xEF\xBB\xBF[Event \"B\"]\n\n1. d4 *\n",
    b"[Event \"A\n[White \"a\"]\n\n1. e4 *\n[Event.2 \"B\"]\n\n1. d4 *\n",
    b"{heading}\n% escaped [Event \"X\"]\n[Event \"A\"]\n\n1. e2e4 ; [Event \"Y\"]\n*\n{end}",
    b"[Event \"A\"] stray\n[Site \"s\"]\n\n1. e4 1-0 % 2. d4\n",
];

/// A xorshift generator from a fixed seed: the inputs are the same at every run.
struct Generator(u64);

impl Generator {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % u64::try_from(limit).unwrap_or(u64::MAX)).unwrap_or_default()
    }
}

/// `count` inputs made of those of [`INPUTS`], joined and damaged.
pub(crate) fn mutated(count: usize) -> impl Iterator<Item = Vec<u8>> {
    const PIECES: [&[u8]; 18] = [
        b"[Event \"x\"]",
        b"[Site \"y\"]",
        b"\n",
        b"\r",
        b"\n\n",
        b"{",
        b"}",
        b";",
        b"%",
        b"[",
        b"]",
        b"\"",
        b"\\",
        b"*",
        b" 1-0 ",
        b" e4 ",
        b"(",
        b"\xEF\xBB\xBF",
    ];
    let mut generator = Generator(0x9E37_79B9_7F4A_7C15);
    (0..count).map(move |_| {
        let mut input = Vec::new();
        for _ in 0..=generator.below(3) {
            input.extend_from_slice(INPUTS[generator.below(INPUTS.len())]);
        }
        for _ in 0..=generator.below(5) {
            let at = generator.below(input.len());
            let end = (at + generator.below(4)).min(input.len());
            input.splice(at..end, PIECES[generator.below(PIECES.len())].iter().copied());
        }
        input
    })
}
