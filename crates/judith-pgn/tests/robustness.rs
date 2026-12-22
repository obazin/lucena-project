//! Input that must not panic, overflow the stack or stop the reader from advancing (`.claude/rules/testing.md`): every fixture cut at every byte.

use judith_pgn::{Control, Reader, Visitor};

/// The hand-written fixtures of `tests/fixtures`.
const FIXTURES: [&[u8]; 10] = [
    include_bytes!("fixtures/tags.pgn"),
    include_bytes!("fixtures/results.pgn"),
    include_bytes!("fixtures/missing-result.pgn"),
    include_bytes!("fixtures/adjacent-games.pgn"),
    include_bytes!("fixtures/no-tags.pgn"),
    include_bytes!("fixtures/byte-order-mark.pgn"),
    include_bytes!("fixtures/errors/malformed-tag.pgn"),
    include_bytes!("fixtures/errors/unterminated-tag-value.pgn"),
    include_bytes!("fixtures/comments.pgn"),
    include_bytes!("fixtures/errors/unterminated-comment.pgn"),
];

/// A visitor answering every event with the same control, counting the games.
struct Answering(Control);

impl Visitor<'_> for Answering {
    type Output = ();

    fn begin_tags(&mut self) -> Control {
        self.0
    }

    fn tag(&mut self, _: &[u8], _: &[u8]) -> Control {
        self.0
    }

    fn begin_movetext(&mut self) -> Control {
        self.0
    }

    fn comment(&mut self, _: &[u8]) -> Control {
        self.0
    }

    fn result(&mut self, _: judith_pgn::GameResult) -> Control {
        self.0
    }

    fn error(&mut self, _: judith_pgn::PgnError) -> Control {
        self.0
    }

    fn end_game(&mut self) {}
}

/// Reads `input` to its end under each control, checking that every game takes at least one byte.
fn read_to_end(input: &[u8]) {
    for control in [Control::Continue, Control::Skip, Control::Stop] {
        let mut reader = Reader::new(input);
        let mut games = 0;
        while reader.read_game(&mut Answering(control)).is_some() {
            games += 1;
            assert!(
                games <= input.len(),
                "more games than bytes in {:?}",
                input.escape_ascii().to_string()
            );
        }
    }
}

#[test]
fn every_fixture_cut_at_every_byte_is_read_to_its_end() {
    for fixture in FIXTURES {
        for length in 0..=fixture.len() {
            read_to_end(&fixture[..length]);
        }
    }
}
