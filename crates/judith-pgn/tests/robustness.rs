//! Input that must not panic, overflow the stack or stop the reader from advancing (`.claude/rules/testing.md`): every fixture cut at every byte.

use judith_pgn::{Control, Reader, Visitor};

/// The hand-written fixtures of `tests/fixtures`.
const FIXTURES: [&[u8]; 19] = [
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
    include_bytes!("fixtures/variations.pgn"),
    include_bytes!("fixtures/errors/unmatched-closing-parenthesis.pgn"),
    include_bytes!("fixtures/errors/unclosed-variation.pgn"),
    include_bytes!("fixtures/errors/result-in-variation.pgn"),
    include_bytes!("fixtures/nags.pgn"),
    include_bytes!("fixtures/errors/invalid-nag.pgn"),
    include_bytes!("fixtures/moves.pgn"),
    include_bytes!("fixtures/errors/invalid-san.pgn"),
    include_bytes!("fixtures/glyphs.pgn"),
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

    fn san(&mut self, _: judith::San, _: &[u8]) -> Control {
        self.0
    }

    fn nag(&mut self, _: judith_pgn::Nag) -> Control {
        self.0
    }

    fn begin_variation(&mut self) -> Control {
        self.0
    }

    fn end_variation(&mut self) -> Control {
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

/// Counts the variations begun and ended, and the errors, of each game.
#[derive(Default)]
struct Variations {
    begun: usize,
    ended: usize,
    errors: Vec<judith_pgn::PgnErrorKind>,
}

impl Visitor<'_> for Variations {
    type Output = (usize, usize, Vec<judith_pgn::PgnErrorKind>);

    fn begin_variation(&mut self) -> Control {
        self.begun += 1;
        Control::Continue
    }

    fn end_variation(&mut self) -> Control {
        self.ended += 1;
        Control::Continue
    }

    fn error(&mut self, error: judith_pgn::PgnError) -> Control {
        self.errors.push(error.kind());
        Control::Continue
    }

    fn end_game(&mut self) -> Self::Output {
        let output = core::mem::take(self);
        (output.begun, output.ended, output.errors)
    }
}

/// 100,000 nested variations, closed or left open, read by a depth counter with no recursion: visited, skipped and stopped.
#[test]
fn a_hundred_thousand_nested_variations_overflow_nothing() {
    const DEPTH: usize = 100_000;
    let mut closed = b"1. e4 ".to_vec();
    closed.extend(core::iter::repeat_n(b'(', DEPTH));
    closed.extend(b"1. d4");
    closed.extend(core::iter::repeat_n(b')', DEPTH));
    closed.extend(b" *");
    let open = closed[..6 + DEPTH + 5].to_vec();
    assert_eq!(
        Reader::new(&closed).read_game(&mut Variations::default()),
        Some((DEPTH, DEPTH, vec![]))
    );
    assert_eq!(
        Reader::new(&open).read_game(&mut Variations::default()),
        Some((DEPTH, 0, vec![judith_pgn::PgnErrorKind::UnclosedVariation]))
    );
    read_to_end(&closed);
    read_to_end(&open);
}

/// 20,000 comments before the tags, each placed in the tag section by looking ahead once for the whole run, not once a comment.
#[test]
fn a_run_of_comments_before_the_tags_is_looked_ahead_once() {
    const COMMENTS: usize = 20_000;
    let mut input = b"{c} ".repeat(COMMENTS);
    input.extend(b"[Event \"A\"] *");
    let mut reader = Reader::new(&input);
    assert!(reader.read_game(&mut Answering(Control::Continue)).is_some());
    assert!(reader.read_game(&mut Answering(Control::Continue)).is_none());
}

/// 20,000 lines of tags left open: each value stops at the next line starting with `[`, so reading stays linear.
#[test]
fn a_run_of_unterminated_tag_values_is_read_in_linear_time() {
    const LINES: usize = 20_000;
    let input = b"[A \"x\n".repeat(LINES);
    read_to_end(&input);
}
