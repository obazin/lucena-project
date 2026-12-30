//! The games `luigi` gives are those `edwards::Reader` reads, each with its own tags and movetext, whatever the size of the chunks and the number of threads: over the fixtures, inputs a search for tags would cut wrong, and their mutations from a fixed seed.

use std::num::NonZeroUsize;

use edwards::{Control, PgnError, PgnErrorKind, Reader, Visitor, read_refused_word};
use lucena::San;
use luigi::dispatcher::DispatchOptions;
use luigi::slicer::PerGameSlices;
use luigi::{GameTags, SimplifiedGame, extract_tags_in_games, simplified_game_batches};

/// The number of mutated inputs.
const MUTATIONS: usize = 3_000;

const FIXTURES: [&[u8]; 16] = [
    include_bytes!("fixtures/sample.pgn"),
    include_bytes!("../../edwards/tests/fixtures/adjacent-games.pgn"),
    include_bytes!("../../edwards/tests/fixtures/byte-order-mark.pgn"),
    include_bytes!("../../edwards/tests/fixtures/comments.pgn"),
    include_bytes!("../../edwards/tests/fixtures/glyphs.pgn"),
    include_bytes!("../../edwards/tests/fixtures/missing-result.pgn"),
    include_bytes!("../../edwards/tests/fixtures/moves.pgn"),
    include_bytes!("../../edwards/tests/fixtures/no-tags.pgn"),
    include_bytes!("../../edwards/tests/fixtures/punctuation.pgn"),
    include_bytes!("../../edwards/tests/fixtures/results.pgn"),
    include_bytes!("../../edwards/tests/fixtures/tags.pgn"),
    include_bytes!("../../edwards/tests/fixtures/variations.pgn"),
    include_bytes!("../../edwards/tests/fixtures/errors/malformed-tag.pgn"),
    include_bytes!("../../edwards/tests/fixtures/errors/unclosed-variation.pgn"),
    include_bytes!("../../edwards/tests/fixtures/errors/unterminated-comment.pgn"),
    include_bytes!("../../edwards/tests/fixtures/errors/unterminated-tag-value.pgn"),
];

/// Inputs whose boundaries a search for `[Event ` or a blank line misses.
const INPUTS: [&[u8]; 14] = [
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

/// A game read whole: its raw tag pairs, and the bytes after its last tag up to the next game, but for the blanks before them.
type Game<'input> = (Vec<(Vec<u8>, Vec<u8>)>, &'input [u8]);

/// Collects the tags of what the reader takes for a game, and whether it is one, with a tag, broken or not, or a move, and holds a comment left open after its first tag.
struct Collecting<'input> {
    input: &'input [u8],
    tags: Vec<(Vec<u8>, Vec<u8>)>,
    is_game: bool,
    has_tag: bool,
    open_comment: bool,
}

impl Collecting<'_> {
    /// A comment left open before the first tag ends there, and is no fault of the game.
    fn see_tag(&mut self) {
        self.is_game = true;
        self.open_comment &= self.has_tag;
        self.has_tag = true;
    }
}

impl<'input> Visitor<'input> for Collecting<'input> {
    type Output = ();

    fn tag(&mut self, name: &'input [u8], value: &'input [u8]) -> Control {
        self.see_tag();
        self.tags.push((name.to_vec(), value.to_vec()));
        Control::Continue
    }

    fn san(&mut self, _: San, _: &'input [u8]) -> Control {
        self.is_game = true;
        Control::Continue
    }

    fn error(&mut self, error: PgnError) -> Control {
        match error.kind() {
            PgnErrorKind::MalformedTag | PgnErrorKind::UnterminatedTagValue => self.see_tag(),
            PgnErrorKind::InvalidSan(_) => self.is_game |= read_refused_word(self.input, error.offset()).is_some(),
            PgnErrorKind::UnterminatedComment => self.open_comment = true,
            _ => {}
        }
        Control::Continue
    }

    fn end_game(&mut self) {}
}

/// The games of `input` as one reader reads them from its start to its end, `None` for one with a comment left open. Text starting with a `%` after a result on its line is none.
fn read_alone(input: &[u8]) -> Vec<Option<Game<'_>>> {
    let mut reader = Reader::new(input);
    // The games, with where their movetext starts, and where it ends: at the next one.
    let mut found: Vec<(Collecting<'_>, usize)> = Vec::new();
    let mut ends = Vec::new();
    loop {
        let start = reader.offset();
        let mut collecting = Collecting {
            input,
            tags: Vec::new(),
            is_game: false,
            has_tag: false,
            open_comment: false,
        };
        if reader.read_game(&mut collecting).is_none() {
            break;
        }
        if collecting.is_game && input.get(start) != Some(&b'%') {
            found.push((collecting, reader.movetext_offset()));
            ends.push(start);
        }
    }
    ends.push(input.len());
    found
        .into_iter()
        .zip(ends.into_iter().skip(1))
        .map(|((game, movetext), end)| {
            (!game.open_comment).then(|| (game.tags, input[movetext..end].trim_ascii_start()))
        })
        .collect()
}

#[expect(clippy::unwrap_used, reason = "a test helper: a zero size is a failed test")]
fn number(value: usize) -> NonZeroUsize {
    NonZeroUsize::new(value).unwrap()
}

/// The games of `input` as the import gives them, and how many it skipped: each batch in its order, the batches in any.
fn import(input: &[u8], chunk_bytes: usize, threads: usize) -> (Vec<SimplifiedGame>, usize) {
    let options = DispatchOptions::default()
        .with_chunk_bytes(number(chunk_bytes))
        .with_threads(number(threads));
    let mut games = Vec::new();
    let mut skipped = 0;
    for batch in simplified_game_batches(input.to_vec(), options) {
        skipped += batch.skipped();
        games.extend(batch);
    }
    (games, skipped)
}

fn check(input: &[u8]) {
    let shown = input.escape_ascii();
    let alone = read_alone(input);
    let read: Vec<Game<'_>> = alone.iter().flatten().cloned().collect();
    for (chunk_bytes, threads) in [(1, 1), (64, 1), (1 << 20, 1), (64, 4)] {
        let (imported, skipped) = import(input, chunk_bytes, threads);
        let mut imported: Vec<Game<'_>> = imported
            .iter()
            .map(|game| (game.tags().pairs().to_vec(), game.movetext()))
            .collect();
        let mut expected = read.clone();
        if threads > 1 {
            imported.sort();
            expected.sort();
        }
        assert_eq!(
            imported, expected,
            "chunks of {chunk_bytes}, {threads} threads: {shown}"
        );
        assert_eq!(skipped, alone.len() - read.len(), "{shown}");
    }
    let tags = extract_tags_in_games(input).map(|tags| tags.ok().map(GameTags::into_pairs));
    assert!(
        tags.eq(alone.iter().map(|game| game.clone().map(|(tags, _)| tags))),
        "{shown}"
    );
    // The slices are one a game, and hold every byte from the first on.
    let slices: Vec<&[u8]> = PerGameSlices::new(input).collect();
    assert_eq!(slices.len(), alone.len(), "{shown}");
    assert!(input.ends_with(&slices.concat()), "{shown}");
}

#[test]
fn the_games_are_the_reader_s_whatever_the_chunks() {
    for input in FIXTURES.into_iter().chain(INPUTS) {
        check(input);
    }
    assert_eq!(read_alone(FIXTURES[0]).len(), 10);
}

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

#[test]
fn the_games_of_mutated_inputs_are_the_reader_s_whatever_the_chunks() {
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
    for _ in 0..MUTATIONS {
        let mut input = Vec::new();
        for _ in 0..=generator.below(3) {
            input.extend_from_slice(INPUTS[generator.below(INPUTS.len())]);
        }
        for _ in 0..=generator.below(5) {
            let at = generator.below(input.len());
            let end = (at + generator.below(4)).min(input.len());
            input.splice(at..end, PIECES[generator.below(PIECES.len())].iter().copied());
        }
        check(&input);
    }
}

/// 100,000 games on one line, each tag followed by moves: the line is judged once, not once a game, so the import stays linear.
#[test]
fn games_sharing_a_line_are_read_in_linear_time() {
    const GAMES: usize = 100_000;
    let mut input = b"e4 *[Event \"x\"] ".repeat(GAMES);
    input.extend(b"\n[Site \"y\"]\n\n*\n");
    let (games, skipped) = import(&input, 1 << 20, 4);
    assert_eq!((games.len(), skipped), (GAMES + 1, 0));
}
