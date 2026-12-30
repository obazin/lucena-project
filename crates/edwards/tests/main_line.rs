//! Conformance suite of the main line of a game (`crates/edwards/docs/main-line.md`): every case of `crates/edwards/tests/fixtures/main_line_cases.json` must give exactly the expected text and its hash, or the expected error. The hashes were computed independently of this crate, as `printf '%s' '<text>' | sha256sum`. Another implementation of the definition must pass the same file.

#![cfg(feature = "line-hash")]

use edwards::{
    Control, GameResult, GameStart, GameStartError, MainLineError, Reader, Replay, ReplayHandler, main_line,
    main_line_hash,
};
use lucena::{Move, Position, San};
use serde::Deserialize;

/// Raised when a case is added; a released case is never removed.
const CASE_COUNT: usize = 102;

#[derive(Deserialize)]
struct Case {
    name: String,
    pgn: String,
    text: Option<String>,
    sha256: Option<String>,
    error: Option<String>,
    ply: Option<u32>,
}

/// Lowercase hex of `bytes`.
fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut text, byte| {
        // Writing to a String never fails.
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// Why a case has no main line.
#[derive(Debug)]
enum Failure {
    Start(GameStartError),
    MainLine(MainLineError),
}

impl Failure {
    /// The name the cases give to the error.
    fn name(&self) -> &'static str {
        match self {
            Failure::Start(GameStartError::Variant { .. }) => "variant",
            Failure::Start(GameStartError::Fen { .. }) => "start_position",
            Failure::Start(GameStartError::Tag { .. }) => "tags",
            Failure::MainLine(MainLineError::NoMoves) => "no_moves",
            Failure::MainLine(MainLineError::Unreadable { .. }) => "unreadable",
            Failure::MainLine(MainLineError::Illegal { .. }) => "illegal",
            Failure::MainLine(MainLineError::Ambiguous { .. }) => "ambiguous",
            Failure::MainLine(MainLineError::NullMove { .. }) => "null_move",
            _ => "unknown",
        }
    }

    /// The ply where the main line stopped.
    fn ply(&self) -> Option<u32> {
        match self {
            Failure::Start(_) => None,
            Failure::MainLine(error) => error.ply(),
        }
    }
}

/// The main line of a game from the start its tags give, and its hash without
/// a prefix.
fn read(game: &[u8]) -> Result<(String, [u8; 32]), Failure> {
    let start = GameStart::of_game(game).map_err(Failure::Start)?;
    let text = main_line(start, game).map_err(Failure::MainLine)?;
    let hash = main_line_hash(b"", start, game).map_err(Failure::MainLine)?;
    Ok((text, hash))
}

#[test]
fn every_case_gives_its_expected_text_or_error() {
    let cases: Vec<Case> = serde_json::from_str(include_str!("fixtures/main_line_cases.json"))
        .expect("the conformance file is valid JSON");
    assert_eq!(cases.len(), CASE_COUNT, "the suite lost or gained cases");
    for case in cases {
        let outcome = read(case.pgn.as_bytes());
        match (&case.text, &case.sha256, &case.error) {
            (Some(text), Some(sha256), None) => {
                let (read_text, hash) =
                    outcome.unwrap_or_else(|failure| panic!("{}: expected a main line, got {failure:?}", case.name));
                assert_eq!(&read_text, text, "{}: text", case.name);
                assert_eq!(&hex(&hash), sha256, "{}: hash", case.name);
            }
            (None, None, Some(error)) => {
                let failure = outcome.expect_err(&case.name);
                assert_eq!(failure.name(), error, "{}: error ({failure:?})", case.name);
                assert_eq!(failure.ply(), case.ply, "{}: ply ({failure:?})", case.name);
            }
            _ => panic!("{}: a case has either a text and its hash, or an error", case.name),
        }
    }
}

/// The position before the first move the replayer plays in a game, if it plays one: a tag starting another game would otherwise end the first before its moves.
#[derive(Default)]
struct StartOfReplay {
    first: Option<Position>,
}

impl ReplayHandler<'_> for StartOfReplay {
    type Output = Option<Position>;

    fn chess_move(&mut self, position: &Position, _: Move, _: San) -> Control {
        self.first = Some(*position);
        Control::Stop
    }

    fn end_game(&mut self, _: &Position, _: Option<GameResult>) -> Self::Output {
        self.first
    }
}

/// The four fields of a position that a text starts with.
fn fields(position: &Position) -> String {
    position.epd_with_legal_en_passant().to_string()
}

/// A game that has a text starts from the same position in the replayer, whatever its tags (decision 0017).
#[test]
fn the_replayer_starts_a_game_from_the_same_position() {
    let cases: Vec<Case> = serde_json::from_str(include_str!("fixtures/main_line_cases.json"))
        .expect("the conformance file is valid JSON");
    let mut compared = 0;
    for case in cases.iter().filter(|case| case.text.is_some()) {
        let start = GameStart::of_game(case.pgn.as_bytes()).expect(&case.name).position();
        let mut replay = Replay::new(StartOfReplay::default());
        let replayed = Reader::new(case.pgn.as_bytes()).read_game(&mut replay).flatten();
        if let Some(replayed) = replayed {
            compared += 1;
            assert_eq!(fields(&replayed), fields(&start), "{}", case.name);
        }
    }
    assert!(compared > 40, "{compared} games compared");
}

#[test]
fn the_prefix_is_hashed_before_the_text() {
    // printf '%s' 'example-v1:e2e4 e7e5' | sha256sum
    let hash = main_line_hash(b"example-v1:", GameStart::Standard, b"1. e4 e5 *").unwrap();
    assert_eq!(
        hex(&hash),
        "a11533d8f053be47ac6e2b241e9d32c78b4bb3eaa1feb9f3165ee7c908a6d18d"
    );
}

#[test]
fn the_start_position_is_hashed_with_the_moves() {
    // printf '%s' 'example-v1:4k3/8/8/8/8/8/8/4K3 w - - e1e2' | sha256sum
    let start = GameStart::from_fen("4k3/8/8/8/8/8/8/4K3 w - - 0 1").unwrap();
    let hash = main_line_hash(b"example-v1:", start, b"1. Ke2 *").unwrap();
    assert_eq!(
        hex(&hash),
        "e575bd4d6b52f8acaee771017923b78519ef7adc34eb7eed2255d0140adf5a5a"
    );
}

#[test]
fn the_start_is_the_argument_whatever_the_tags_say() {
    let game = b"[FEN \"4k3/8/8/8/8/8/8/4K3 w - - 0 1\"]\n\n1. e4 *";
    assert_eq!(main_line(GameStart::Standard, game).unwrap(), "e2e4");
}

#[test]
fn a_standard_position_given_as_a_fen_start_adds_nothing_to_the_text() {
    let start = GameStart::Fen(lucena::Position::starting());
    assert!(start.is_standard());
    assert_eq!(main_line(start, b"1. e4 *").unwrap(), "e2e4");
}
