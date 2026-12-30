//! lucena's PGN reader against pgn-reader, on a corpus of real games and on the reader's quirk fixtures, and its replayer against shakmaty on the corpus and on the fixtures with no fault (`docs/design.md`, Conformance).
//!
//! Each library reads the same bytes through a visitor recording what it is given, as one list of events per game: tags with their raw values, the start of the movetext, each move written in the standard's form, NAGs, comments, variations, results. On the corpus the lists must be equal, game by game; on the quirk fixtures, the stream of all their games' events, lucena's faults counted rather than compared, since pgn-reader reports none. Where the two libraries part ways by design, the difference is resolved from the PGN standard and recorded below with its reason. Release builds (`just perft`) read the whole corpus, debug builds its first games.
//!
//! The replay is compared position by position: every position of each game's main line, from its start to where it ends, as its FEN with every en passant square written (decision 0002) and its Zobrist hash (decision 0009), lucena's from its replayer, shakmaty's from the moves pgn-reader reads, played by shakmaty; and the result of each game.
//!
//! pgn-reader and shakmaty are GPL-licensed: only their published API is used, and only here (`.claude/rules/clean-room.md`).

use core::fmt::{self, Debug, Formatter};
use core::ops::ControlFlow;

use edwards::{Control, GameResult, Nag, PgnError, Reader, Replay, ReplayError, ReplayHandler, Visitor};
use lucena::{Move, Position, San};
use pgn_reader::{KnownOutcome, Outcome, RawComment, RawTag, SanPlus, Skip};
use shakmaty::fen::Fen;
use shakmaty::zobrist::Zobrist64;
use shakmaty::{CastlingMode, Chess, Color, EnPassantMode, Position as _};

/// The corpus: 14,280 games of FIDE events, tags and moves (`lucena-conformance/tests/fixtures/README.md`).
const CORPUS: &[u8] = include_bytes!("fixtures/sample.pgn");

/// The number of games of the corpus.
const CORPUS_GAMES: usize = 14_280;

/// The games read from the corpus: all of them in release builds, the first in debug builds.
const GAMES: usize = if cfg!(debug_assertions) { 500 } else { CORPUS_GAMES };

/// The reader's hand-written fixtures, each with its name.
const QUIRK_FIXTURES: [(&str, &[u8]); 20] = [
    (
        "adjacent-games.pgn",
        include_bytes!("../../crates/edwards/tests/fixtures/adjacent-games.pgn"),
    ),
    (
        "byte-order-mark.pgn",
        include_bytes!("../../crates/edwards/tests/fixtures/byte-order-mark.pgn"),
    ),
    (
        "comments.pgn",
        include_bytes!("../../crates/edwards/tests/fixtures/comments.pgn"),
    ),
    (
        "errors/invalid-nag.pgn",
        include_bytes!("../../crates/edwards/tests/fixtures/errors/invalid-nag.pgn"),
    ),
    (
        "errors/invalid-san.pgn",
        include_bytes!("../../crates/edwards/tests/fixtures/errors/invalid-san.pgn"),
    ),
    (
        "errors/malformed-tag.pgn",
        include_bytes!("../../crates/edwards/tests/fixtures/errors/malformed-tag.pgn"),
    ),
    (
        "errors/result-in-variation.pgn",
        include_bytes!("../../crates/edwards/tests/fixtures/errors/result-in-variation.pgn"),
    ),
    (
        "errors/unclosed-variation.pgn",
        include_bytes!("../../crates/edwards/tests/fixtures/errors/unclosed-variation.pgn"),
    ),
    (
        "errors/unmatched-closing-parenthesis.pgn",
        include_bytes!("../../crates/edwards/tests/fixtures/errors/unmatched-closing-parenthesis.pgn"),
    ),
    (
        "errors/unterminated-comment.pgn",
        include_bytes!("../../crates/edwards/tests/fixtures/errors/unterminated-comment.pgn"),
    ),
    (
        "errors/unterminated-tag-value.pgn",
        include_bytes!("../../crates/edwards/tests/fixtures/errors/unterminated-tag-value.pgn"),
    ),
    (
        "glyphs.pgn",
        include_bytes!("../../crates/edwards/tests/fixtures/glyphs.pgn"),
    ),
    (
        "missing-result.pgn",
        include_bytes!("../../crates/edwards/tests/fixtures/missing-result.pgn"),
    ),
    (
        "moves.pgn",
        include_bytes!("../../crates/edwards/tests/fixtures/moves.pgn"),
    ),
    (
        "nags.pgn",
        include_bytes!("../../crates/edwards/tests/fixtures/nags.pgn"),
    ),
    (
        "no-tags.pgn",
        include_bytes!("../../crates/edwards/tests/fixtures/no-tags.pgn"),
    ),
    (
        "punctuation.pgn",
        include_bytes!("../../crates/edwards/tests/fixtures/punctuation.pgn"),
    ),
    (
        "results.pgn",
        include_bytes!("../../crates/edwards/tests/fixtures/results.pgn"),
    ),
    (
        "tags.pgn",
        include_bytes!("../../crates/edwards/tests/fixtures/tags.pgn"),
    ),
    (
        "variations.pgn",
        include_bytes!("../../crates/edwards/tests/fixtures/variations.pgn"),
    ),
];

/// Bytes of the input, shown as escaped ASCII when a test fails.
#[derive(Clone, PartialEq, Eq)]
struct Text(Vec<u8>);

impl Debug for Text {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "\"{}\"", self.0.escape_ascii())
    }
}

/// One thing a library gave its visitor.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Event {
    BeginTags,
    Tag(Text, Text),
    BeginMovetext,
    /// A move, in the standard's form with its suffix.
    San(String),
    Nag(u8),
    Comment(Text),
    BeginVariation,
    EndVariation,
    /// A result, as its marker.
    Result(&'static str),
    /// A fault lucena reports; pgn-reader reports none.
    Error(String),
    EndGame,
}

/// The termination marker of `result` (PGN standard, section 8.2.6).
const fn marker(result: GameResult) -> &'static str {
    match result {
        GameResult::WhiteWins => "1-0",
        GameResult::BlackWins => "0-1",
        GameResult::Draw => "1/2-1/2",
        GameResult::Unknown => "*",
    }
}

/// lucena's events of one game.
#[derive(Default)]
struct LucenaRecorder {
    events: Vec<Event>,
}

impl<'input> Visitor<'input> for LucenaRecorder {
    type Output = Vec<Event>;

    fn begin_tags(&mut self) -> Control {
        self.events.push(Event::BeginTags);
        Control::Continue
    }

    fn tag(&mut self, name: &'input [u8], value: &'input [u8]) -> Control {
        self.events.push(Event::Tag(Text(name.to_vec()), Text(value.to_vec())));
        Control::Continue
    }

    fn begin_movetext(&mut self) -> Control {
        self.events.push(Event::BeginMovetext);
        Control::Continue
    }

    fn comment(&mut self, comment: &'input [u8]) -> Control {
        self.events.push(Event::Comment(Text(comment.to_vec())));
        Control::Continue
    }

    fn san(&mut self, san: San, _token: &'input [u8]) -> Control {
        self.events.push(Event::San(san.to_string()));
        Control::Continue
    }

    fn nag(&mut self, nag: Nag) -> Control {
        self.events.push(Event::Nag(nag.value()));
        Control::Continue
    }

    fn begin_variation(&mut self) -> Control {
        self.events.push(Event::BeginVariation);
        Control::Continue
    }

    fn end_variation(&mut self) -> Control {
        self.events.push(Event::EndVariation);
        Control::Continue
    }

    fn result(&mut self, result: GameResult) -> Control {
        self.events.push(Event::Result(marker(result)));
        Control::Continue
    }

    fn error(&mut self, error: PgnError) -> Control {
        self.events.push(Event::Error(error.to_string()));
        Control::Continue
    }

    fn end_game(&mut self) -> Vec<Event> {
        self.events.push(Event::EndGame);
        core::mem::take(&mut self.events)
    }
}

/// pgn-reader's events of one game, kept in the tags and then the movetext it hands back.
struct ReferenceRecorder;

impl pgn_reader::Visitor for ReferenceRecorder {
    type Tags = Vec<Event>;
    type Movetext = Vec<Event>;
    type Output = Vec<Event>;

    fn begin_tags(&mut self) -> ControlFlow<Vec<Event>, Vec<Event>> {
        ControlFlow::Continue(vec![Event::BeginTags])
    }

    fn tag(&mut self, tags: &mut Vec<Event>, name: &[u8], value: RawTag<'_>) -> ControlFlow<Vec<Event>> {
        tags.push(Event::Tag(Text(name.to_vec()), Text(value.as_bytes().to_vec())));
        ControlFlow::Continue(())
    }

    fn begin_movetext(&mut self, mut tags: Vec<Event>) -> ControlFlow<Vec<Event>, Vec<Event>> {
        tags.push(Event::BeginMovetext);
        ControlFlow::Continue(tags)
    }

    fn san(&mut self, movetext: &mut Vec<Event>, san_plus: SanPlus) -> ControlFlow<Vec<Event>> {
        movetext.push(Event::San(san_plus.to_string()));
        ControlFlow::Continue(())
    }

    fn nag(&mut self, movetext: &mut Vec<Event>, nag: pgn_reader::Nag) -> ControlFlow<Vec<Event>> {
        movetext.push(Event::Nag(nag.0));
        ControlFlow::Continue(())
    }

    fn comment(&mut self, movetext: &mut Vec<Event>, comment: RawComment<'_>) -> ControlFlow<Vec<Event>> {
        movetext.push(Event::Comment(Text(comment.as_bytes().to_vec())));
        ControlFlow::Continue(())
    }

    fn begin_variation(&mut self, movetext: &mut Vec<Event>) -> ControlFlow<Vec<Event>, Skip> {
        movetext.push(Event::BeginVariation);
        ControlFlow::Continue(Skip(false))
    }

    fn end_variation(&mut self, movetext: &mut Vec<Event>) -> ControlFlow<Vec<Event>> {
        movetext.push(Event::EndVariation);
        ControlFlow::Continue(())
    }

    fn outcome(&mut self, movetext: &mut Vec<Event>, outcome: Outcome) -> ControlFlow<Vec<Event>> {
        movetext.push(Event::Result(outcome.as_str()));
        ControlFlow::Continue(())
    }

    fn end_game(&mut self, mut movetext: Vec<Event>) -> Vec<Event> {
        movetext.push(Event::EndGame);
        movetext
    }
}

/// lucena's events of the first `limit` games of `input`.
fn lucena_games(input: &[u8], limit: usize) -> Vec<Vec<Event>> {
    let mut reader = Reader::new(input);
    let mut recorder = LucenaRecorder::default();
    let mut games = Vec::new();
    while games.len() < limit
        && let Some(game) = reader.read_game(&mut recorder)
    {
        games.push(game);
    }
    games
}

/// pgn-reader's events of the first `limit` games of `input`, or the error with which it stops reading.
fn reference_games(input: &[u8], limit: usize) -> Result<Vec<Vec<Event>>, String> {
    let mut reader = pgn_reader::Reader::new(input);
    let mut games = Vec::new();
    while games.len() < limit {
        match reader.read_game(&mut ReferenceRecorder) {
            Ok(Some(game)) => games.push(game),
            Ok(None) => break,
            Err(error) => return Err(format!("pgn-reader stops after {} games: {error}", games.len())),
        }
    }
    Ok(games)
}

/// The first game whose events differ, with both lists, or the difference in the number of games.
fn first_difference(lucena: &[Vec<Event>], reference: &[Vec<Event>]) -> Option<String> {
    if let Some(index) = lucena.iter().zip(reference).position(|(ours, theirs)| ours != theirs) {
        return Some(format!(
            "game {index}:\n  lucena:     {:?}\n  pgn-reader: {:?}",
            lucena[index], reference[index]
        ));
    }
    (lucena.len() != reference.len()).then(|| format!("{} games against {}", lucena.len(), reference.len()))
}

/// The games of the corpus pgn-reader reads as two, by their index in lucena's reading: a comment, a blank line, then the result, and no move. pgn-reader ends the game at the blank line and reads the result as a game of its own; a movetext ends at its termination marker (section 8.2.6), so the result is the game's.
const SPLIT_BY_PGN_READER: [usize; 2] = [11_656, 11_661];

/// lucena's games of the corpus, each game of `SPLIT_BY_PGN_READER` read so split in two, as pgn-reader gives them.
fn split_as_pgn_reader(mut games: Vec<Vec<Event>>) -> Vec<Vec<Event>> {
    let read = games.len();
    for &index in SPLIT_BY_PGN_READER.iter().rev().filter(|index| **index < read) {
        let game = &mut games[index];
        let tail = game.split_off(game.len() - 2);
        assert_eq!(
            tail,
            [Event::Result("0-1"), Event::EndGame],
            "game {index}: no longer a game whose result follows a comment"
        );
        game.push(Event::EndGame);
        games.insert(
            index + 1,
            vec![
                Event::BeginTags,
                Event::BeginMovetext,
                Event::Result("0-1"),
                Event::EndGame,
            ],
        );
    }
    games
}

/// Every game of the corpus gives the same events to both readers, but for the games pgn-reader splits, and none is a fault.
#[test]
fn the_corpus_reads_as_pgn_reader_reads_it() {
    let mut lucena = lucena_games(CORPUS, GAMES + 1);
    if GAMES == CORPUS_GAMES {
        assert_eq!(lucena.len(), CORPUS_GAMES, "games read past the corpus's last");
    }
    lucena.truncate(GAMES);
    assert_eq!(lucena.len(), GAMES);
    let count = |wanted: fn(&Event) -> bool| lucena.iter().flatten().filter(|event| wanted(event)).count();
    assert!(count(|event| matches!(event, Event::San(_))) > 40 * GAMES);
    assert!(count(|event| matches!(event, Event::Tag(..))) >= 7 * GAMES);
    assert_eq!(count(|event| matches!(event, Event::Error(_))), 0);
    let lucena = split_as_pgn_reader(lucena);
    let reference = reference_games(CORPUS, lucena.len()).unwrap_or_else(|error| panic!("{error}"));
    if let Some(difference) = first_difference(&lucena, &reference) {
        panic!("{difference}");
    }
    if GAMES == CORPUS_GAMES {
        assert_eq!(
            reference_games(CORPUS, usize::MAX).map(|games| games.len()),
            Ok(lucena.len())
        );
    }
}

/// A tag of `name` and raw `value`.
fn tag(name: &str, value: &str) -> Event {
    Event::Tag(Text(name.as_bytes().to_vec()), Text(value.as_bytes().to_vec()))
}

/// A comment of `text`.
fn comment(text: &str) -> Event {
    Event::Comment(Text(text.as_bytes().to_vec()))
}

/// A move written `text`.
fn san(text: &str) -> Event {
    Event::San(text.to_owned())
}

/// Where the two readers part ways by design on a quirk fixture: the events lucena gives, in the stream of the fixture's games, which pgn-reader gives as `reference` instead, and why lucena's are the PGN standard's (or the decision lucena follows).
struct Difference {
    fixture: &'static str,
    lucena: Vec<Event>,
    reference: Vec<Event>,
    reason: &'static str,
}

/// The differences between the readers on the punctuation after moves (decision 0011).
fn punctuation_differences() -> Vec<Difference> {
    use Event::{EndVariation, Nag};
    vec![
        Difference {
            fixture: "punctuation.pgn",
            lucena: vec![san("e4"), san("e5")],
            reference: vec![san("e4")],
            reason: "lucena drops one comma ending a move, as it does a full stop (decision 0011); pgn-reader reads the move before a full stop and drops the one before a comma",
        },
        Difference {
            fixture: "punctuation.pgn",
            lucena: vec![Nag(1), san("exd6")],
            reference: vec![Nag(1)],
            reason: "a comma after e.p., both dropped (decisions 0010 and 0011); pgn-reader drops the move",
        },
        Difference {
            fixture: "punctuation.pgn",
            lucena: vec![EndVariation, san("e8=Q")],
            reference: vec![EndVariation],
            reason: "a comma after a promotion without = (decisions 0008 and 0011); pgn-reader drops the move",
        },
    ]
}

/// Every other difference between the readers on the quirk fixtures, faults aside (`FAULTS`).
fn differences() -> Vec<Difference> {
    use Event::{BeginMovetext, BeginTags, EndGame, EndVariation, Nag, Result};
    vec![
        Difference {
            fixture: "adjacent-games.pgn",
            lucena: vec![
                Result("0-1"),
                EndGame,
                BeginTags,
                tag("Event", "C"),
                BeginMovetext,
                Result("*"),
            ],
            reference: vec![Result("0-1"), Result("*")],
            reason: "a termination marker ends its game (section 8.2.6), so the tag after it starts the next one; pgn-reader reads on to the next marker and drops the tag",
        },
        Difference {
            fixture: "comments.pgn",
            lucena: vec![comment(" to the end of the line"), san("Nf3")],
            reference: vec![san("Nf3")],
            reason: "a semicolon starts a comment to the end of the line (section 5), which pgn-reader does not report",
        },
        Difference {
            fixture: "comments.pgn",
            lucena: vec![comment("{ braces in a line comment }"), san("Bb5")],
            reference: vec![san("Bb5")],
            reason: "a semicolon comment, braces inside it (section 5)",
        },
        Difference {
            fixture: "tags.pgn",
            lucena: vec![tag("Spaced", "value")],
            reference: vec![tag("  Spaced  ", "value")],
            reason: "a tag name is a symbol, the tokens of a tag pair apart by whitespace (sections 7 and 8.1); pgn-reader keeps the spaces in the name",
        },
        Difference {
            fixture: "errors/malformed-tag.pgn",
            lucena: vec![tag("Round", "1")],
            reference: vec![tag("", "no name"), tag("Date", "2026.12.22"), tag("Round", "1")],
            reason: "a tag pair is a name, a symbol starting with a letter or digit, a string and a right bracket (sections 7 and 8.1): lucena reports one missing any of them as a malformed tag and drops it (PgnErrorKind::MalformedTag); pgn-reader reads a tag with no name and one with no bracket",
        },
        Difference {
            fixture: "errors/unterminated-tag-value.pgn",
            lucena: vec![tag("Site", "B")],
            reference: vec![tag("Event", "A]"), tag("Site", "B")],
            reason: "a string ends at its closing quote (section 7), and lucena lets a value run over lines only when that quote comes before a line opening a tag pair (decision 0010): [Event \"A] is left open, a fault, and the next line read; pgn-reader ends the value at the line's end",
        },
        Difference {
            fixture: "errors/invalid-san.pgn",
            lucena: vec![BeginMovetext, san("e4")],
            reference: vec![BeginMovetext, san("--"), san("--"), san("e4")],
            reason: "the standard has no null move (section 8.2.3): lucena's lenient SAN refuses -- and Z0 (decision 0008), each a fault; pgn-reader reads both as null moves",
        },
        Difference {
            fixture: "moves.pgn",
            lucena: vec![san("e8=Q"), san("exd5")],
            reference: vec![san("ed5")],
            reason: "lucena reads SAN leniently, a promotion without = and a pawn's capture without x, and writes it back in the standard's form (decision 0008); pgn-reader drops e8Q and keeps ed5 as written",
        },
        Difference {
            fixture: "glyphs.pgn",
            lucena: vec![
                san("Nf3"),
                san("exd6"),
                san("exd6"),
                san("exd6"),
                Nag(1),
                san("exd6"),
                Nag(1),
            ],
            reference: vec![san("Nf3"), Nag(3), Nag(1), san("exd6"), Nag(1), san("exd6"), Nag(1)],
            reason: "!!! is none of the six annotation glyphs (section 8.2.3.8), a fault for lucena where pgn-reader reads !! then !; lucena drops e.p. after a capture, glued or apart (decision 0010), and gives the four captures where pgn-reader gives two",
        },
        Difference {
            fixture: "errors/result-in-variation.pgn",
            lucena: vec![san("d4"), EndVariation],
            reference: vec![san("d4"), Result("1-0"), EndVariation],
            reason: "a termination marker ends the movetext, never a variation (section 8.2.6): lucena reports one inside a variation as a fault and reads on; pgn-reader gives it as the variation's result",
        },
        Difference {
            fixture: "errors/unmatched-closing-parenthesis.pgn",
            lucena: vec![san("e4"), san("e5")],
            reference: vec![san("e4"), EndVariation, san("e5")],
            reason: "a right parenthesis closes a variation only after its left one (section 8.2.5): lucena reports one with no variation open as a fault; pgn-reader gives it as a variation's end",
        },
    ]
}

/// The fixtures pgn-reader refuses to read, each with why lucena reads it.
const REFUSED: [(&str, &str); 1] = [(
    "errors/unterminated-comment.pgn",
    "lucena reports a brace comment left open, which ends the game with the input (decision 0010); pgn-reader stops with an error",
)];

/// The faults lucena reports in each quirk fixture, counted from its bytes; a fixture not named holds none. The faults are left out of the comparison, pgn-reader reporting none, and their kinds and offsets are checked by edwards's own tests.
const FAULTS: [(&str, usize); 9] = [
    // $256, a $ alone and a NAG past a byte.
    ("errors/invalid-nag.pgn", 3),
    // --, Z0 and Xe4.
    ("errors/invalid-san.pgn", 3),
    // [Site] with no value, [ "no name"] with no name, [Date "…" with no right bracket.
    ("errors/malformed-tag.pgn", 3),
    ("errors/result-in-variation.pgn", 1),
    ("errors/unclosed-variation.pgn", 1),
    ("errors/unmatched-closing-parenthesis.pgn", 1),
    ("errors/unterminated-comment.pgn", 1),
    ("errors/unterminated-tag-value.pgn", 1),
    // !!!, none of the six glyphs.
    ("glyphs.pgn", 1),
];

/// The stream of every game's events, faults left out.
fn stream(games: &[Vec<Event>]) -> Vec<Event> {
    games
        .iter()
        .flatten()
        .filter(|event| !matches!(event, Event::Error(_)))
        .cloned()
        .collect()
}

/// `events` with the first run equal to `run` replaced by `replacement`, or `None` when no run is.
fn replace_run(events: &[Event], run: &[Event], replacement: &[Event]) -> Option<Vec<Event>> {
    let start = events.windows(run.len()).position(|window| window == run)?;
    let mut replaced = events[..start].to_vec();
    replaced.extend_from_slice(replacement);
    replaced.extend_from_slice(&events[start + run.len()..]);
    Some(replaced)
}

/// Each quirk fixture gives the same events to both readers, but for the differences recorded, each of which must still be found, and holds the faults recorded; the fixtures pgn-reader refuses are refused still.
#[test]
fn the_quirk_fixtures_read_as_pgn_reader_reads_them_but_for_the_differences_recorded() {
    let mut differences = differences();
    differences.extend(punctuation_differences());
    let mut failures = Vec::new();
    for (name, input) in QUIRK_FIXTURES {
        let lucena = lucena_games(input, usize::MAX);
        let faults = lucena
            .iter()
            .flatten()
            .filter(|event| matches!(event, Event::Error(_)))
            .count();
        let expected_faults = FAULTS
            .iter()
            .find(|(fixture, _)| *fixture == name)
            .map_or(0, |(_, count)| *count);
        if faults != expected_faults {
            failures.push(format!("{name}: {faults} faults, not {expected_faults}: {lucena:?}"));
        }
        let refused = REFUSED.iter().any(|(fixture, _)| *fixture == name);
        let reference = match (reference_games(input, usize::MAX), refused) {
            (Ok(reference), false) => reference,
            (Err(_), true) => continue,
            (Ok(_), true) => {
                failures.push(format!("{name}: pgn-reader reads it now, lucena gives {lucena:?}"));
                continue;
            }
            (Err(error), false) => {
                failures.push(format!("{name}: {error}"));
                continue;
            }
        };
        let mut expected = stream(&lucena);
        for difference in differences.iter().filter(|difference| difference.fixture == name) {
            match replace_run(&expected, &difference.lucena, &difference.reference) {
                Some(replaced) => expected = replaced,
                None => failures.push(format!(
                    "{name}: the difference is gone ({}): {:?}",
                    difference.reason, difference.lucena
                )),
            }
        }
        let reference = stream(&reference);
        if expected != reference {
            failures.push(format!(
                "{name}:\n  lucena, differences applied: {expected:?}\n  pgn-reader:                   {reference:?}"
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// One game's main line replayed: each position, from the start to where it ends, as its FEN and its Zobrist hash; the result; the faults found.
#[derive(PartialEq, Eq, Debug)]
struct Replayed {
    positions: Vec<(String, u64)>,
    result: Option<&'static str>,
    faults: Vec<String>,
}

/// lucena's replay of one game, through its replayer, and the en passant squares of every game replayed, so that a corpus losing the positions decision 0009 is about fails.
#[derive(Default)]
struct LucenaReplay {
    positions: Vec<(String, u64)>,
    faults: Vec<String>,
    en_passant_squares: usize,
    legal_en_passant_squares: usize,
}

impl LucenaReplay {
    /// Records `position`, its FEN and its Zobrist hash, and counts its en passant square.
    fn record(&mut self, position: &Position) {
        let fen = position.fen().to_string();
        self.en_passant_squares += usize::from(fen.split(' ').nth(3) != Some("-"));
        self.legal_en_passant_squares += usize::from(position.legal_en_passant_square().is_some());
        self.positions.push((fen, position.zobrist().value()));
    }
}

impl ReplayHandler<'_> for LucenaReplay {
    type Output = Replayed;

    fn chess_move(&mut self, position: &Position, _chess_move: Move, _san: San) -> Control {
        self.record(position);
        Control::Continue
    }

    fn error(&mut self, error: ReplayError) -> Control {
        self.faults.push(error.to_string());
        Control::Continue
    }

    fn end_game(&mut self, position: &Position, result: Option<GameResult>) -> Replayed {
        self.record(position);
        Replayed {
            positions: core::mem::take(&mut self.positions),
            result: result.map(marker),
            faults: core::mem::take(&mut self.faults),
        }
    }
}

/// lucena's replays of the first `limit` games of `input`, and the handler with its counts.
fn lucena_replays(input: &[u8], limit: usize) -> (Vec<Replayed>, LucenaReplay) {
    let mut reader = Reader::new(input);
    let mut replay = Replay::new(LucenaReplay::default());
    let mut games = Vec::new();
    while games.len() < limit
        && let Some(game) = reader.read_game(&mut replay)
    {
        games.push(game);
    }
    (games, replay.into_handler())
}

/// shakmaty's replay of one game, from the moves pgn-reader reads: the main line only, variations skipped as pgn-reader skips them by default, from the position of the game's `FEN` tag when it has one.
struct ReferenceReplay;

/// A game being replayed by shakmaty: its position, and what the game has recorded so far. A `FEN` tag shakmaty refuses, a `Variant` tag or a move shakmaty refuses is a fault, and the rest of the main line is not played.
struct ReferenceGame {
    position: Chess,
    broken: bool,
    replayed: Replayed,
}

/// shakmaty's FEN, every en passant square written, as lucena writes it (decision 0002), and its 64-bit Zobrist hash on the PolyGlot table, the en passant file counted only when the capture is legal, as lucena counts it (decision 0009).
fn reference_position(position: &Chess) -> (String, u64) {
    (
        Fen::from_position(position, EnPassantMode::Always).to_string(),
        position.zobrist_hash::<Zobrist64>(EnPassantMode::Legal).0,
    )
}

/// shakmaty's position from the value of a `FEN` tag, or `None` when it refuses it.
fn reference_start(fen: &[u8]) -> Option<Chess> {
    Fen::from_ascii(fen).ok()?.into_position(CastlingMode::Standard).ok()
}

impl pgn_reader::Visitor for ReferenceReplay {
    type Tags = ReferenceGame;
    type Movetext = ReferenceGame;
    type Output = Replayed;

    fn begin_tags(&mut self) -> ControlFlow<Replayed, ReferenceGame> {
        ControlFlow::Continue(ReferenceGame {
            position: Chess::default(),
            broken: false,
            replayed: Replayed {
                positions: Vec::new(),
                result: None,
                faults: Vec::new(),
            },
        })
    }

    fn tag(&mut self, game: &mut ReferenceGame, name: &[u8], value: RawTag<'_>) -> ControlFlow<Replayed> {
        match name {
            b"FEN" => {
                if let Some(position) = reference_start(value.as_bytes()) {
                    game.position = position;
                } else {
                    game.broken = true;
                    game.replayed
                        .faults
                        .push(format!("shakmaty refuses the FEN {}", value.as_bytes().escape_ascii()));
                }
            }
            b"Variant" => {
                game.broken = true;
                game.replayed
                    .faults
                    .push(format!("a Variant tag, {}", value.as_bytes().escape_ascii()));
            }
            _ => {}
        }
        ControlFlow::Continue(())
    }

    fn begin_movetext(&mut self, game: ReferenceGame) -> ControlFlow<Replayed, ReferenceGame> {
        ControlFlow::Continue(game)
    }

    fn san(&mut self, game: &mut ReferenceGame, san_plus: SanPlus) -> ControlFlow<Replayed> {
        if game.broken {
            return ControlFlow::Continue(());
        }
        match san_plus.san.to_move(&game.position) {
            Ok(chess_move) => {
                game.replayed.positions.push(reference_position(&game.position));
                game.position.play_unchecked(chess_move);
            }
            Err(error) => {
                game.broken = true;
                game.replayed
                    .faults
                    .push(format!("shakmaty refuses {san_plus}: {error}"));
            }
        }
        ControlFlow::Continue(())
    }

    fn outcome(&mut self, game: &mut ReferenceGame, outcome: Outcome) -> ControlFlow<Replayed> {
        game.replayed.result = Some(match outcome {
            Outcome::Known(KnownOutcome::Decisive { winner: Color::White }) => "1-0",
            Outcome::Known(KnownOutcome::Decisive { winner: Color::Black }) => "0-1",
            Outcome::Known(KnownOutcome::Draw) => "1/2-1/2",
            Outcome::Unknown => "*",
        });
        ControlFlow::Continue(())
    }

    fn end_game(&mut self, mut game: ReferenceGame) -> Replayed {
        game.replayed.positions.push(reference_position(&game.position));
        game.replayed
    }
}

/// shakmaty's replays of the first `limit` games of `input`, or the error with which pgn-reader stops reading.
fn reference_replays(input: &[u8], limit: usize) -> Result<Vec<Replayed>, String> {
    let mut reader = pgn_reader::Reader::new(input);
    let mut games = Vec::new();
    while games.len() < limit {
        match reader.read_game(&mut ReferenceReplay) {
            Ok(Some(game)) => games.push(game),
            Ok(None) => break,
            Err(error) => return Err(format!("pgn-reader stops after {} games: {error}", games.len())),
        }
    }
    Ok(games)
}

/// shakmaty's replays of the first `limit` games of the corpus, each game pgn-reader splits made one again: the second part, the result alone, gives its result to the first, which has none, both parts ending on the starting position with no fault.
fn corpus_reference_replays(limit: usize) -> Result<Vec<Replayed>, String> {
    let splits = SPLIT_BY_PGN_READER.iter().filter(|index| **index < limit).count();
    let mut games = reference_replays(CORPUS, limit + splits)?;
    for &index in SPLIT_BY_PGN_READER.iter().filter(|index| **index < limit) {
        let second = games.remove(index + 1);
        let first = &mut games[index];
        assert_eq!(
            second.positions, first.positions,
            "game {index}: the parts pgn-reader splits it into"
        );
        assert!(
            first.result.is_none() && first.faults.is_empty() && second.faults.is_empty(),
            "game {index}: the parts pgn-reader splits it into"
        );
        first.result = second.result;
    }
    Ok(games)
}

/// Every position lucena's replayer reaches on the corpus is shakmaty's, from the moves pgn-reader reads: the main line of each game, its last position and its result, and no fault; the corpus holds en passant squares with a legal capture and without.
#[test]
fn the_corpus_replays_as_shakmaty_plays_it() {
    let (lucena, counts) = lucena_replays(CORPUS, GAMES);
    assert_eq!(lucena.len(), GAMES);
    let reference = corpus_reference_replays(GAMES).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(reference.len(), GAMES);
    for (index, (ours, theirs)) in lucena.iter().zip(&reference).enumerate() {
        assert_eq!(ours, theirs, "game {index}, lucena then shakmaty");
    }
    let positions: usize = lucena.iter().map(|game| game.positions.len()).sum();
    assert!(positions > 80 * GAMES, "{positions} positions in {GAMES} games");
    assert!(counts.legal_en_passant_squares > 0);
    assert!(counts.en_passant_squares > counts.legal_en_passant_squares);
}

/// The fixtures with no fault whose games and main-line moves pgn-reader reads as lucena does, each replayed: from a `FEN` tag, past variations, comments, NAGs and glyphs between moves (`annotated.pgn`), and full stops and check signs apart after them (`replay/punctuation.pgn`), up to a result missing, and through en passant, the four promotions, long castling and disambiguation (`replay/rules.pgn`).
const REPLAYED_FIXTURES: [(&str, &[u8]); 14] = [
    (
        "replay/rules.pgn",
        include_bytes!("../../crates/edwards/tests/fixtures/replay/rules.pgn"),
    ),
    ("annotated.pgn", include_bytes!("fixtures/annotated.pgn")),
    (
        "replay/punctuation.pgn",
        include_bytes!("../../crates/edwards/tests/fixtures/replay/punctuation.pgn"),
    ),
    (
        "replay/standard-example.pgn",
        include_bytes!("../../crates/edwards/tests/fixtures/replay/standard-example.pgn"),
    ),
    (
        "replay/variation.pgn",
        include_bytes!("../../crates/edwards/tests/fixtures/replay/variation.pgn"),
    ),
    (
        "replay/fen-start.pgn",
        include_bytes!("../../crates/edwards/tests/fixtures/replay/fen-start.pgn"),
    ),
    (
        "variations.pgn",
        include_bytes!("../../crates/edwards/tests/fixtures/variations.pgn"),
    ),
    (
        "results.pgn",
        include_bytes!("../../crates/edwards/tests/fixtures/results.pgn"),
    ),
    (
        "missing-result.pgn",
        include_bytes!("../../crates/edwards/tests/fixtures/missing-result.pgn"),
    ),
    (
        "comments.pgn",
        include_bytes!("../../crates/edwards/tests/fixtures/comments.pgn"),
    ),
    (
        "no-tags.pgn",
        include_bytes!("../../crates/edwards/tests/fixtures/no-tags.pgn"),
    ),
    (
        "nags.pgn",
        include_bytes!("../../crates/edwards/tests/fixtures/nags.pgn"),
    ),
    (
        "tags.pgn",
        include_bytes!("../../crates/edwards/tests/fixtures/tags.pgn"),
    ),
    (
        "byte-order-mark.pgn",
        include_bytes!("../../crates/edwards/tests/fixtures/byte-order-mark.pgn"),
    ),
];

/// Every position lucena's replayer reaches on the fixtures with no fault is shakmaty's, and the result of each game.
#[test]
fn the_fixtures_with_no_fault_replay_as_shakmaty_plays_them() {
    let mut failures = Vec::new();
    for (name, input) in REPLAYED_FIXTURES {
        let (lucena, _) = lucena_replays(input, usize::MAX);
        match reference_replays(input, usize::MAX) {
            Ok(reference) if reference == lucena => {}
            Ok(reference) => {
                let game = lucena.iter().zip(&reference).position(|(ours, theirs)| ours != theirs);
                failures.push(match game {
                    Some(index) => format!(
                        "{name}, game {index}:\n  lucena:   {:?}\n  shakmaty: {:?}",
                        lucena[index], reference[index]
                    ),
                    None => format!("{name}: {} games against {}", lucena.len(), reference.len()),
                });
            }
            Err(error) => failures.push(format!("{name}: {error}")),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
