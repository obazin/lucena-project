//! Input that must not panic, overflow the stack or stop the reader from advancing (`.claude/rules/testing.md`): every fixture cut at every byte, deep nesting and long runs, and random and mutated input from a fixed seed, read by the reader under each control and replayed by the replayer, whose moves are checked legal, the only legal moves their SAN names, and read back from the SAN lucena writes for them; and the games found, the same whether their movetexts are read or skipped.

use edwards::{Control, GameResult, Nag, PgnError, PgnErrorKind, Reader, Replay, ReplayError, ReplayHandler, Visitor};
use lucena::{Move, Position, Role, San};

/// The hand-written fixtures of `tests/fixtures`, the replay's among them.
const FIXTURES: [&[u8]; 29] = [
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
    include_bytes!("fixtures/punctuation.pgn"),
    include_bytes!("fixtures/replay/standard-example.pgn"),
    include_bytes!("fixtures/replay/variation.pgn"),
    include_bytes!("fixtures/replay/reader-fault.pgn"),
    include_bytes!("fixtures/replay/fen-start.pgn"),
    include_bytes!("fixtures/replay/bad-fen.pgn"),
    include_bytes!("fixtures/replay/variant.pgn"),
    include_bytes!("fixtures/replay/unplayable-moves.pgn"),
    include_bytes!("fixtures/replay/rules.pgn"),
    include_bytes!("fixtures/replay/punctuation.pgn"),
];

/// A visitor answering every event with the same control, counting the events and failing at the first past its limit.
struct Answering {
    control: Control,
    events: usize,
    limit: usize,
}

impl Answering {
    const fn new(control: Control, limit: usize) -> Answering {
        Answering {
            control,
            events: 0,
            limit,
        }
    }

    fn answer(&mut self) -> Control {
        self.events += 1;
        assert!(self.events <= self.limit, "more than {} events", self.limit);
        self.control
    }
}

impl Visitor<'_> for Answering {
    type Output = ();

    fn begin_tags(&mut self) -> Control {
        self.answer()
    }

    fn tag(&mut self, _: &[u8], _: &[u8]) -> Control {
        self.answer()
    }

    fn begin_movetext(&mut self) -> Control {
        self.answer()
    }

    fn comment(&mut self, _: &[u8]) -> Control {
        self.answer()
    }

    fn san(&mut self, _: San, _: &[u8]) -> Control {
        self.answer()
    }

    fn nag(&mut self, _: Nag) -> Control {
        self.answer()
    }

    fn begin_variation(&mut self) -> Control {
        self.answer()
    }

    fn end_variation(&mut self) -> Control {
        self.answer()
    }

    fn result(&mut self, _: GameResult) -> Control {
        self.answer()
    }

    fn error(&mut self, _: PgnError) -> Control {
        self.answer()
    }

    fn end_game(&mut self) {
        self.answer();
    }
}

/// Reads `input` to its end under each control, checking that every game takes at least one byte and that the events stay within a bound linear in the input, at each event: each token takes at least one byte and gives at most two events, each game four more, so a reader giving events without advancing fails at the first past the bound rather than running on.
fn read_to_end(input: &[u8]) {
    for control in [Control::Continue, Control::Skip, Control::Stop] {
        let mut reader = Reader::new(input);
        let limit = 8 * (input.len() + 1);
        let mut visitor = Answering::new(control, limit);
        let mut games = 0;
        while reader.read_game(&mut visitor).is_some() {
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
    errors: Vec<PgnErrorKind>,
}

impl Visitor<'_> for Variations {
    type Output = (usize, usize, Vec<PgnErrorKind>);

    fn begin_variation(&mut self) -> Control {
        self.begun += 1;
        Control::Continue
    }

    fn end_variation(&mut self) -> Control {
        self.ended += 1;
        Control::Continue
    }

    fn error(&mut self, error: PgnError) -> Control {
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
        Some((DEPTH, 0, vec![PgnErrorKind::UnclosedVariation]))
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
    assert!(
        reader
            .read_game(&mut Answering::new(Control::Continue, usize::MAX))
            .is_some()
    );
    assert!(
        reader
            .read_game(&mut Answering::new(Control::Continue, usize::MAX))
            .is_none()
    );
}

/// 20,000 lines of tags left open: each value stops at the next line starting with `[`, so reading stays linear.
#[test]
fn a_run_of_unterminated_tag_values_is_read_in_linear_time() {
    const LINES: usize = 20_000;
    let input = b"[A \"x\n".repeat(LINES);
    read_to_end(&input);
}

/// 100,000 pieces of stray text after a tag, a comment, a tag or a game between them, all on one line: the line is judged once, not once a piece, so reading stays linear.
#[test]
fn a_line_of_stray_text_after_a_tag_is_judged_once() {
    for (piece, ending) in [
        (&b"z{}"[..], &b""[..]),
        (b"e4{}", b""),
        (b"e4{}", b"!!!!"),
        (b"z[C \"x\"]", b""),
        (b"z[Event \"x\"]", b""),
        (b"e4 *[Event \"x\"]", b""),
    ] {
        let mut input = b"[Event \"x\"] ".to_vec();
        input.extend(piece.repeat(100_000));
        input.extend(ending.repeat(25_000));
        input.extend(b"\n[B \"y\"]\n\n*\n");
        let mut reader = Reader::new(&input);
        while reader
            .read_game(&mut Answering::new(Control::Continue, usize::MAX))
            .is_some()
        {}
    }
}

/// 100,000 byte-order marks between the words of a skipped movetext, before the `-` a result holds: the scan never goes back past one, so skipping stays linear.
#[test]
fn a_skipped_movetext_full_of_byte_order_marks_is_passed_over_once() {
    let mut input = b"[A \"x\"]\n\n".to_vec();
    input.extend(b"a\xEF\xBB\xBF".repeat(100_000));
    input.push(b'-');
    assert_eq!(tags_of_games(&input, Control::Skip).len(), 1);
}

/// A xorshift generator from a fixed seed: the inputs are the same at every run.
struct Generator(u64);

impl Generator {
    const fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// A number below `bound`, which is at least 1.
    fn below(&mut self, bound: usize) -> usize {
        let bound = u64::try_from(bound).unwrap_or(u64::MAX).max(1);
        usize::try_from(self.next() % bound).unwrap_or(0)
    }

    const fn byte(&mut self) -> u8 {
        self.next().to_le_bytes()[0]
    }

    /// A byte that means something in PGN, or any byte one time in four.
    fn pgn_byte(&mut self) -> u8 {
        const PGN_BYTES: &[u8] = b"[]\"\\{}();%$!?.,-0123456789abcdefghpKQRBNOxe=+#*/<>_ \t\n\r";
        if self.below(4) == 0 {
            self.byte()
        } else {
            PGN_BYTES[self.below(PGN_BYTES.len())]
        }
    }
}

/// Whether `chess_move` is a move `san` names: castling to its side, or a move that is not castling, by the role, to the destination and with the promotion written, from the origin's file and rank where the SAN writes them, a pawn's file being the destination's when none is written.
fn names(san: San, chess_move: Move) -> bool {
    match (san.castling_side(), san.destination()) {
        (Some(side), _) => chess_move.castling_side() == Some(side),
        (None, Some(destination)) => {
            let origin_file = if san.role() == Some(Role::Pawn) {
                Some(san.origin_file().unwrap_or(destination.file()))
            } else {
                san.origin_file()
            };
            chess_move.castling_side().is_none()
                && san.role() == Some(chess_move.role())
                && destination == chess_move.destination()
                && san.promotion() == chess_move.promotion()
                && origin_file.is_none_or(|file| file == chess_move.origin().file())
                && san.origin_rank().is_none_or(|rank| rank == chess_move.origin().rank())
        }
        (None, None) => false,
    }
}

/// A replay handler checking each move it is given against the rules: legal in its position, the only legal move its SAN names, and read back to itself from the SAN lucena writes for it. It answers tags, moves and faults with the same control, and counts the moves given and the games ended.
struct CheckingReplay {
    control: Control,
    moves: usize,
    games: usize,
}

impl ReplayHandler<'_> for CheckingReplay {
    type Output = ();

    fn tag(&mut self, _: &[u8], _: &[u8]) -> Control {
        self.control
    }

    fn chess_move(&mut self, position: &Position, chess_move: Move, san: San) -> Control {
        assert!(
            position.legal_moves().contains(chess_move),
            "{san} given as an illegal move in {}",
            position.fen()
        );
        let named = position
            .legal_moves()
            .iter()
            .filter(|candidate| names(san, *candidate))
            .count();
        assert!(
            names(san, chess_move) && named == 1,
            "{san} given as {}, one of {named} legal moves it names, in {}",
            lucena::Uci::from_move(chess_move),
            position.fen()
        );
        let written = San::from_move(position, chess_move);
        assert_eq!(
            written.to_move(position),
            Ok(chess_move),
            "{san} given as a move whose SAN, {written}, reads back to another in {}",
            position.fen()
        );
        self.moves += 1;
        self.control
    }

    fn error(&mut self, _: ReplayError) -> Control {
        self.control
    }

    fn end_game(&mut self, _: &Position, _: Option<GameResult>) {
        self.games += 1;
    }
}

/// Replays `input` to its end under each control, each game ending once; the moves replayed under `Continue`.
fn replay_to_end(input: &[u8]) -> usize {
    let mut replayed = 0;
    for control in [Control::Continue, Control::Skip, Control::Stop] {
        let mut reader = Reader::new(input);
        let mut replay = Replay::new(CheckingReplay {
            control,
            moves: 0,
            games: 0,
        });
        let mut games = 0;
        while reader.read_game(&mut replay).is_some() {
            games += 1;
            assert!(
                games <= input.len(),
                "more games than bytes in {:?}",
                input.escape_ascii().to_string()
            );
        }
        assert_eq!(replay.handler().games, games);
        if control == Control::Continue {
            replayed = replay.handler().moves;
        }
    }
    replayed
}

/// The number of inputs of each kind the seeded tests read.
const INPUTS: usize = 20_000;

/// Random input from a fixed seed, up to 512 bytes, half of it any bytes and half the bytes PGN gives meaning to, read and replayed to its end.
#[test]
fn random_input_is_read_and_replayed_to_its_end() {
    let mut generator = Generator(0x9E37_79B9_7F4A_7C15);
    for index in 0..INPUTS {
        let length = generator.below(513);
        let input: Vec<u8> = if index % 2 == 0 {
            (0..length).map(|_| generator.byte()).collect()
        } else {
            (0..length).map(|_| generator.pgn_byte()).collect()
        };
        read_to_end(&input);
        replay_to_end(&input);
    }
}

/// `fixture` changed one to four times: a byte replaced or one of its bits flipped, the input cut, a short run of bytes inserted, or a slice of it copied elsewhere.
fn mutate(fixture: &[u8], generator: &mut Generator) -> Vec<u8> {
    let mut input = fixture.to_vec();
    for _ in 0..=generator.below(4) {
        let length = input.len();
        match generator.below(5) {
            0 if length > 0 => {
                let index = generator.below(length);
                input[index] = generator.pgn_byte();
            }
            1 => input.truncate(generator.below(length + 1)),
            2 => {
                let place = generator.below(length + 1);
                let run: Vec<u8> = (0..=generator.below(8)).map(|_| generator.pgn_byte()).collect();
                input.splice(place..place, run);
            }
            3 if length > 0 => {
                let start = generator.below(length);
                let end = start + 1 + generator.below((length - start).min(64));
                let copy = input[start..end].to_vec();
                let place = generator.below(length + 1);
                input.splice(place..place, copy);
            }
            4 if length > 0 => {
                let index = generator.below(length);
                input[index] ^= 1 << generator.below(8);
            }
            _ => {}
        }
    }
    input
}

/// The fixtures mutated from a fixed seed, read and replayed to their end, many of their moves still played.
#[test]
fn mutated_fixtures_are_read_and_replayed_to_their_end() {
    let mut generator = Generator(0xD1B5_4A32_D192_ED03);
    let mut moves = 0;
    for index in 0..INPUTS {
        let input = mutate(FIXTURES[index % FIXTURES.len()], &mut generator);
        read_to_end(&input);
        moves += replay_to_end(&input);
    }
    assert!(moves > 2 * INPUTS, "{moves} moves replayed");
}

/// A visitor giving each game's tags, its movetext read or skipped.
struct Tags<'input> {
    movetext: Control,
    tags: Vec<(&'input [u8], &'input [u8])>,
}

impl<'input> Visitor<'input> for Tags<'input> {
    type Output = Vec<(&'input [u8], &'input [u8])>;

    fn tag(&mut self, name: &'input [u8], value: &'input [u8]) -> Control {
        self.tags.push((name, value));
        Control::Continue
    }

    fn begin_movetext(&mut self) -> Control {
        self.movetext
    }

    fn error(&mut self, _: PgnError) -> Control {
        Control::Continue
    }

    fn end_game(&mut self) -> Self::Output {
        core::mem::take(&mut self.tags)
    }
}

/// The tags of every game of `input`, each movetext answered by `movetext`.
fn tags_of_games(input: &[u8], movetext: Control) -> Vec<Vec<(&[u8], &[u8])>> {
    let mut reader = Reader::new(input);
    let mut visitor = Tags {
        movetext,
        tags: Vec::new(),
    };
    core::iter::from_fn(|| reader.read_game(&mut visitor)).collect()
}

/// The mutated fixtures and random input from a fixed seed, each before one more game, hold the same games with the same tags whether their movetexts are read or skipped.
#[test]
fn a_skipped_movetext_ends_where_it_does_when_read() {
    let mut generator = Generator(0xA076_1D64_78BD_642F);
    for index in 0..INPUTS {
        let mut input = if index % 4 == 0 {
            (0..generator.below(513)).map(|_| generator.pgn_byte()).collect()
        } else {
            mutate(FIXTURES[index % FIXTURES.len()], &mut generator)
        };
        input.extend_from_slice(b"\n[Event \"Last\"]\n\n1. e4 *\n");
        let read = tags_of_games(&input, Control::Continue);
        for control in [Control::Skip, Control::Stop] {
            assert_eq!(
                tags_of_games(&input, control),
                read,
                "{control:?}: {}",
                input.escape_ascii()
            );
        }
    }
}

/// Every fixture replayed to its end under each control, its moves checked legal, the only legal moves their SAN names, and read back from the SAN lucena writes for them.
#[test]
fn every_fixture_is_replayed_to_its_end() {
    let moves: usize = FIXTURES.iter().map(|fixture| replay_to_end(fixture)).sum();
    assert!(moves > 100, "{moves} moves replayed");
}
