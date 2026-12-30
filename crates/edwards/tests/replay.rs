//! The replayer against hand-written fixtures: each main-line move with the position before it, written as FEN, and the final position and result, checked against the FENs of the PGN standard (section 16.1.4) and FENs traced by hand from its movetext, each move's origin and destination read from the board.

use edwards::{Control, GameResult, PgnErrorKind, Reader, Replay, ReplayError, ReplayHandler};
use lucena::{Color, FenError, FenSyntaxError, Move, Position, PositionError, San, SanError, Uci};

/// One call the replayer made to the handler, positions written as FEN.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Event {
    Tag(String, String),
    /// A move, with the position before it, its SAN and its UCI.
    Move {
        before: String,
        san: String,
        uci: String,
    },
    /// A fault of the reader, by its kind and offset.
    PgnError(PgnErrorKind, usize),
    /// A fault of the replayer.
    Error(ReplayError),
    EndGame {
        position: String,
        result: Option<GameResult>,
    },
}

/// A handler recording every event, answering each with `control`.
struct Recorder {
    events: Vec<Event>,
    control: fn(&Event) -> Control,
}

impl Recorder {
    fn record(&mut self, event: Event) -> Control {
        let control = (self.control)(&event);
        self.events.push(event);
        control
    }
}

impl<'input> ReplayHandler<'input> for Recorder {
    type Output = Vec<Event>;

    fn tag(&mut self, name: &'input [u8], value: &'input [u8]) -> Control {
        let name = String::from_utf8_lossy(name).into_owned();
        let value = String::from_utf8_lossy(value).into_owned();
        self.record(Event::Tag(name, value))
    }

    fn chess_move(&mut self, position: &Position, chess_move: Move, san: San) -> Control {
        self.record(Event::Move {
            before: position.fen().to_string(),
            san: san.to_string(),
            uci: Uci::from_move(chess_move).to_string(),
        })
    }

    fn error(&mut self, error: ReplayError) -> Control {
        match error {
            ReplayError::Pgn(error) => self.record(Event::PgnError(error.kind(), error.offset())),
            error => self.record(Event::Error(error)),
        }
    }

    fn end_game(&mut self, position: &Position, result: Option<GameResult>) -> Vec<Event> {
        self.events.push(Event::EndGame {
            position: position.fen().to_string(),
            result,
        });
        core::mem::take(&mut self.events)
    }
}

/// Every game of `input` replayed, each handler method answered by `control`.
fn replay_with(input: &[u8], control: fn(&Event) -> Control) -> Vec<Vec<Event>> {
    let mut reader = Reader::new(input);
    let mut replay = Replay::new(Recorder {
        events: Vec::new(),
        control,
    });
    let mut games = Vec::new();
    while let Some(game) = reader.read_game(&mut replay) {
        games.push(game);
    }
    games
}

/// Every game of `input` replayed, the handler continuing everywhere.
fn replay(input: &[u8]) -> Vec<Vec<Event>> {
    replay_with(input, |_| Control::Continue)
}

/// The moves of a game's events, each as its position before, its SAN and its UCI.
fn moves(events: &[Event]) -> Vec<(&str, &str, &str)> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Move { before, san, uci } => Some((before.as_str(), san.as_str(), uci.as_str())),
            _ => None,
        })
        .collect()
}

fn tag(name: &str, value: &str) -> Event {
    Event::Tag(name.to_owned(), value.to_owned())
}

fn end_game(position: &str, result: Option<GameResult>) -> Event {
    Event::EndGame {
        position: position.to_owned(),
        result,
    }
}

/// The sample game of the PGN standard (section 2.3), Fischer against Spassky, 1992, as the standard prints it.
const STANDARD_EXAMPLE: &[u8] = include_bytes!("fixtures/replay/standard-example.pgn");

/// The moves of the standard's sample game as its movetext writes them.
const STANDARD_EXAMPLE_SANS: [&str; 85] = [
    "e4", "e5", "Nf3", "Nc6", "Bb5", "a6", "Ba4", "Nf6", "O-O", "Be7", "Re1", "b5", "Bb3", "d6", "c3", "O-O", "h3",
    "Nb8", "d4", "Nbd7", "c4", "c6", "cxb5", "axb5", "Nc3", "Bb7", "Bg5", "b4", "Nb1", "h6", "Bh4", "c5", "dxe5",
    "Nxe4", "Bxe7", "Qxe7", "exd6", "Qf6", "Nbd2", "Nxd6", "Nc4", "Nxc4", "Bxc4", "Nb6", "Ne5", "Rae8", "Bxf7+",
    "Rxf7", "Nxf7", "Rxe1+", "Qxe1", "Kxf7", "Qe3", "Qg5", "Qxg5", "hxg5", "b3", "Ke6", "a3", "Kd6", "axb4", "cxb4",
    "Ra5", "Nd5", "f3", "Bc8", "Kf2", "Bf5", "Ra7", "g6", "Ra6+", "Kc5", "Ke1", "Nf4", "g3", "Nxh3", "Kd2", "Kb5",
    "Rd6", "Kc5", "Ra6", "Nf2", "g4", "Bd3", "Re6",
];

/// The origin and destination of each move of the sample game, read by hand from the board as the game goes, castling as the king's two-square move.
const STANDARD_EXAMPLE_SQUARES: [&str; 85] = [
    "e2e4", "e7e5", "g1f3", "b8c6", "f1b5", "a7a6", "b5a4", "g8f6", "e1g1", "f8e7", "f1e1", "b7b5", "a4b3", "d7d6",
    "c2c3", "e8g8", "h2h3", "c6b8", "d2d4", "b8d7", "c3c4", "c7c6", "c4b5", "a6b5", "b1c3", "c8b7", "c1g5", "b5b4",
    "c3b1", "h7h6", "g5h4", "c6c5", "d4e5", "f6e4", "h4e7", "d8e7", "e5d6", "e7f6", "b1d2", "e4d6", "d2c4", "d6c4",
    "b3c4", "d7b6", "f3e5", "a8e8", "c4f7", "f8f7", "e5f7", "e8e1", "d1e1", "g8f7", "e1e3", "f6g5", "e3g5", "h6g5",
    "b2b3", "f7e6", "a2a3", "e6d6", "a3b4", "c5b4", "a1a5", "b6d5", "f2f3", "b7c8", "g1f2", "c8f5", "a5a7", "g7g6",
    "a7a6", "d6c5", "f2e1", "d5f4", "g2g3", "f4h3", "e1d2", "c5b5", "a6d6", "b5c5", "d6a6", "h3f2", "g3g4", "f5d3",
    "a6e6",
];

/// The positions before some moves of the sample game, by their index in the main line (0 for 1. e4), each written by hand from the board as the game goes: the castlings, the first captures, the last move.
const STANDARD_EXAMPLE_POSITIONS: [(usize, &str); 7] = [
    (0, "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"),
    // After 1. e4: the standard's own FEN (section 16.1.4).
    (1, "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1"),
    // Before and after 5. O-O.
    (8, "r1bqkb1r/1ppp1ppp/p1n2n2/4p3/B3P3/5N2/PPPP1PPP/RNBQK2R w KQkq - 2 5"),
    (9, "r1bqkb1r/1ppp1ppp/p1n2n2/4p3/B3P3/5N2/PPPP1PPP/RNBQ1RK1 b kq - 3 5"),
    // After 8... O-O.
    (
        16,
        "r1bq1rk1/2p1bppp/p1np1n2/1p2p3/4P3/1BP2N2/PP1P1PPP/RNBQR1K1 w - - 1 9",
    ),
    // After 12. cxb5 axb5 and 17. dxe5 Nxe4.
    (
        24,
        "r1bq1rk1/3nbppp/2pp1n2/1p2p3/3PP3/1B3N1P/PP3PP1/RNBQR1K1 w - - 0 13",
    ),
    (
        34,
        "r2q1rk1/1b1nbpp1/3p3p/2p1P3/1p2n2B/1B3N1P/PP3PP1/RN1QR1K1 w - - 0 18",
    ),
];

/// The position after 43. Re6, the game drawn there.
const STANDARD_EXAMPLE_FINAL: &str = "8/8/4R1p1/2k3p1/1p4P1/1P1b1P2/3K1n2/8 b - - 2 43";

/// The sample game is replayed move by move to its final position and result, its tags handed over in order.
#[test]
fn the_standards_sample_game_is_replayed() {
    let games = replay(STANDARD_EXAMPLE);
    assert_eq!(games.len(), 1);
    let game = &games[0];
    let tags = [
        tag("Event", "F/S Return Match"),
        tag("Site", "Belgrade, Serbia JUG"),
        tag("Date", "1992.11.04"),
        tag("Round", "29"),
        tag("White", "Fischer, Robert J."),
        tag("Black", "Spassky, Boris V."),
        tag("Result", "1/2-1/2"),
    ];
    assert_eq!(game[..7], tags);
    let moves = moves(game);
    assert_eq!(
        moves.iter().map(|chess_move| chess_move.1).collect::<Vec<_>>(),
        STANDARD_EXAMPLE_SANS
    );
    assert_eq!(
        moves.iter().map(|chess_move| chess_move.2).collect::<Vec<_>>(),
        STANDARD_EXAMPLE_SQUARES
    );
    for (index, before) in STANDARD_EXAMPLE_POSITIONS {
        assert_eq!(moves[index].0, before, "before the main line's move {index}");
    }
    assert_eq!(game.len(), 7 + 85 + 1);
    assert_eq!(
        game.last(),
        Some(&end_game(STANDARD_EXAMPLE_FINAL, Some(GameResult::Draw)))
    );
}

/// A variation, nested ones within it, is skipped: the main line goes on from the move before it (PGN standard, section 8.2.5).
#[test]
fn a_variation_is_skipped_and_the_main_line_goes_on() {
    let games = replay(include_bytes!("fixtures/replay/variation.pgn"));
    assert_eq!(games.len(), 1);
    let sans: Vec<_> = moves(&games[0]).iter().map(|chess_move| chess_move.1).collect();
    assert_eq!(sans, ["e4", "e5", "Nf3", "Nc6"]);
    assert_eq!(
        games[0].last(),
        Some(&end_game(
            "r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3",
            Some(GameResult::Unknown)
        ))
    );
}

/// A fault of the reader reaches the handler as it is, with its offset. A NAG refused leaves the main line going on; a word refused as SAN, the null move here, loses a move of it, so the rest of the main line is not played, the result still read.
#[test]
fn a_reader_fault_reaches_the_handler() {
    let games = replay(include_bytes!("fixtures/replay/reader-fault.pgn"));
    assert_eq!(games.len(), 1);
    let invalid_nag = Event::PgnError(PgnErrorKind::InvalidNag, 38);
    let null_move = Event::PgnError(PgnErrorKind::InvalidSan(lucena::SanSyntaxError::NullMove), 46);
    let errors: Vec<_> = games[0]
        .iter()
        .filter(|event| matches!(event, Event::PgnError(..)))
        .collect();
    assert_eq!(errors, [&invalid_nag, &null_move]);
    let sans: Vec<_> = moves(&games[0]).iter().map(|chess_move| chess_move.1).collect();
    assert_eq!(sans, ["e4", "e5"]);
    assert_eq!(
        games[0].last(),
        Some(&end_game(
            "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq e6 0 2",
            Some(GameResult::Unknown)
        ))
    );
}

/// A full stop after a move and a check sign standing apart lose no move of the main line, which is played to its end with no fault (decision 0011).
#[test]
fn punctuation_after_a_move_leaves_the_main_line_going_on() {
    let games = replay(include_bytes!("fixtures/replay/punctuation.pgn"));
    assert_eq!(games.len(), 1);
    assert!(
        !games[0]
            .iter()
            .any(|event| matches!(event, Event::PgnError(..) | Event::Error(_)))
    );
    let sans: Vec<_> = moves(&games[0]).iter().map(|chess_move| chess_move.1).collect();
    assert_eq!(
        sans,
        [
            "e4", "e5", "Nf3", "Nc6", "Bb5", "a6", "Bxc6", "dxc6", "Nxe5", "Qd4", "Nf3", "Qxe4", "Qe2", "Qxe2", "Kxe2"
        ]
    );
    assert_eq!(
        games[0].last(),
        Some(&end_game(
            "r1b1kbnr/1pp2ppp/p1p5/8/8/5N2/PPPPKPPP/RNB4R b kq - 0 8",
            Some(GameResult::Unknown)
        ))
    );
}

/// `Skip` answered to a tag or a move is `Continue`: the game is replayed to its result, its variation still skipped.
#[test]
fn skip_from_a_tag_or_a_move_continues() {
    let skip = |event: &Event| match event {
        Event::Tag(..) | Event::Move { .. } => Control::Skip,
        _ => Control::Continue,
    };
    let games = replay_with(b"[Event \"Skip\"]\n\n1. e4 e5 (1... c5) 2. Nf3 Nc6 *\n", skip);
    assert_eq!(games.len(), 1);
    let sans: Vec<_> = moves(&games[0]).iter().map(|chess_move| chess_move.1).collect();
    assert_eq!(sans, ["e4", "e5", "Nf3", "Nc6"]);
    assert_eq!(
        games[0].last(),
        Some(&end_game(
            "r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3",
            Some(GameResult::Unknown)
        ))
    );
}

/// A handler stopping at a move ends the game once the move is played: no result is read.
#[test]
fn a_handler_stops_the_game_at_a_move() {
    let stop_at_e5 = |event: &Event| match event {
        Event::Move { san, .. } if san == "e5" => Control::Stop,
        _ => Control::Continue,
    };
    let games = replay_with(b"1. e4 e5 2. Nf3 Nc6 1-0\n\n1. d4 *\n", stop_at_e5);
    assert_eq!(games.len(), 2);
    assert_eq!(moves(&games[0]).len(), 2);
    assert_eq!(
        games[0].last(),
        Some(&end_game(
            "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq e6 0 2",
            None
        ))
    );
    assert_eq!(moves(&games[1]).len(), 1);
}

/// A game starts from its `FEN` tag, with White or Black to move: the standard's FENs before and after 2. Nf3 (section 16.1.4).
#[test]
fn a_game_starts_from_its_fen_tag() {
    let before_nf3 = "rnbqkbnr/pp1ppppp/8/2p5/4P3/8/PPPP1PPP/RNBQKBNR w KQkq c6 0 2";
    let after_nf3 = "rnbqkbnr/pp1ppppp/8/2p5/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2";
    let games = replay(include_bytes!("fixtures/replay/fen-start.pgn"));
    assert_eq!(games.len(), 2);
    assert_eq!(moves(&games[0]), [(before_nf3, "Nf3", "g1f3")]);
    assert_eq!(games[0].last(), Some(&end_game(after_nf3, Some(GameResult::Unknown))));
    let before_c5 = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1";
    assert_eq!(
        moves(&games[1]),
        [(before_c5, "c5", "c7c5"), (before_nf3, "Nf3", "g1f3")]
    );
    assert_eq!(games[1].last(), Some(&end_game(after_nf3, Some(GameResult::Unknown))));
}

/// A `FEN` tag lucena refuses, as text or as a position, or whose bytes are not UTF-8, is a fault, and no move is played, the result still read; the next game starts again from the starting position.
#[test]
fn a_fen_tag_lucena_refuses_is_a_fault() {
    let starting = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    let games = replay(include_bytes!("fixtures/replay/bad-fen.pgn"));
    assert_eq!(games.len(), 3);
    let syntax = ReplayError::Fen(FenError::Syntax(FenSyntaxError::SideToMove));
    let position = ReplayError::Fen(FenError::Position(PositionError::MissingKing(Color::White)));
    for (game, error) in games.iter().zip([syntax, position]) {
        assert_eq!(
            game[2..],
            [Event::Error(error), end_game(starting, Some(GameResult::Unknown))]
        );
    }
    assert_eq!(moves(&games[2]).len(), 1);
    let games = replay(b"[FEN \"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1\xff\"]\n\n1. e4 *\n");
    assert_eq!(
        games[0][1..],
        [
            Event::Error(ReplayError::FenNotUtf8),
            end_game(starting, Some(GameResult::Unknown))
        ]
    );
}

/// A `Variant` tag naming anything but standard chess is a fault, reported before its `FEN` tag is read, and no move is played, the result still read; `Standard`, `Chess`, `Normal` and `From Position`, in any case, are standard chess.
#[test]
fn a_variant_other_than_standard_chess_is_a_fault() {
    let starting = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    let games = replay(include_bytes!("fixtures/replay/variant.pgn"));
    assert_eq!(games.len(), 5);
    for game in [&games[0], &games[4]] {
        let errors: Vec<_> = game.iter().filter(|event| matches!(event, Event::Error(_))).collect();
        assert_eq!(errors, [&Event::Error(ReplayError::Variant)]);
        assert_eq!(moves(game).len(), 0);
        assert_eq!(game.last(), Some(&end_game(starting, Some(GameResult::Unknown))));
    }
    for game in &games[1..4] {
        assert!(!game.iter().any(|event| matches!(event, Event::Error(_))), "{game:?}");
        assert_eq!(moves(game).len(), 1);
    }
}

/// A `Variant` tag refusing the game is not undone by another naming standard chess.
#[test]
fn a_refused_variant_stays_refused() {
    let games = replay(b"[Variant \"Chess960\"]\n[Variant \"Standard\"]\n\n1. e4 *\n");
    assert_eq!(games.len(), 1);
    assert!(games[0].contains(&Event::Error(ReplayError::Variant)), "{:?}", games[0]);
    assert_eq!(moves(&games[0]).len(), 0);
}

/// The first `FEN` tag that is not blank gives the start, whatever the case of its name and the ones after it; blanks around a variant's name change nothing.
#[test]
fn the_first_fen_tag_that_is_not_blank_gives_the_start() {
    let kings = "4k3/8/8/8/8/8/8/4K3 w - - 0 1";
    for tags in [
        "[FEN \"4k3/8/8/8/8/8/8/4K3 w - - 0 1\"]\n[FEN \"8/8/8/4k3/8/8/8/4K3 w - - 0 1\"]",
        "[FEN \" \"]\n[FEN \"4k3/8/8/8/8/8/8/4K3 w - - 0 1\"]",
        "[fen \"4k3/8/8/8/8/8/8/4K3 w - - 0 1\"]",
        "[variant \" from position \"]\n[Fen \"4k3/8/8/8/8/8/8/4K3 w - - 0 1\"]",
    ] {
        let input = format!("{tags}\n\n1. Kd2 *\n");
        let games = replay(input.as_bytes());
        assert_eq!(moves(&games[0]), [(kings, "Kd2", "e1d2")], "{tags}");
    }
    let starting = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    assert_eq!(
        moves(&replay(b"[FEN \"\"]\n\n1. e4 *\n")[0]),
        [(starting, "e4", "e2e4")]
    );
    let refused = replay(b"[variant \"Atomic\"]\n\n1. e4 *\n");
    assert!(
        refused[0].contains(&Event::Error(ReplayError::Variant)),
        "{:?}",
        refused[0]
    );
}

/// After a refused variant, `Skip` and `Stop` end the game, no result read, and `Continue` reads its result.
#[test]
fn skip_or_stop_after_a_refused_game_ends_it() {
    let starting = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    let input = b"[Variant \"Crazyhouse\"]\n\n1. e4 1-0\n";
    let skip = |event: &Event| match event {
        Event::Error(_) => Control::Skip,
        _ => Control::Continue,
    };
    let stop = |event: &Event| match event {
        Event::Error(_) => Control::Stop,
        _ => Control::Continue,
    };
    for answer in [skip, stop] {
        assert_eq!(replay_with(input, answer)[0].last(), Some(&end_game(starting, None)));
    }
    assert_eq!(
        replay(input)[0].last(),
        Some(&end_game(starting, Some(GameResult::WhiteWins)))
    );
}

/// The game ends on its `FEN` tag's position when it has no movetext, or when the handler stops it before its movetext; the next game starts from the starting position.
#[test]
fn a_game_with_no_movetext_ends_on_its_fen_tag() {
    let kings = "4k3/8/8/8/8/8/8/4K3 w - - 0 1";
    let games =
        replay(b"[Event \"No movetext\"]\n[FEN \"4k3/8/8/8/8/8/8/4K3 w - - 0 1\"]\n\n[Event \"Next\"]\n\n1. e4 *\n");
    assert_eq!(games.len(), 2);
    assert_eq!(games[0].last(), Some(&end_game(kings, None)));
    let starting = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    assert_eq!(moves(&games[1]), [(starting, "e4", "e2e4")]);
    let stop_at_event = |event: &Event| match event {
        Event::Tag(name, _) if name == "Event" => Control::Stop,
        _ => Control::Continue,
    };
    let games = replay_with(
        b"[FEN \"4k3/8/8/8/8/8/8/4K3 w - - 0 1\"]\n[Event \"Stopped\"]\n\n1. Kd2 *\n",
        stop_at_event,
    );
    assert_eq!(games[0].last(), Some(&end_game(kings, None)));
}

/// A handler stopping the game among its tags, or skipping it at a fault there, still gets the position its later tags give, the Seven Tag Roster first and the `FEN` tag last as the standard orders them (section 8.1.1), and no more tags or faults.
#[test]
fn a_game_stopped_among_its_tags_ends_on_its_fen_tag() {
    let kings = "4k3/8/8/8/8/8/8/4K3 w - - 0 1";
    let stop_at_white = |event: &Event| match event {
        Event::Tag(name, _) if name == "White" => Control::Stop,
        _ => Control::Continue,
    };
    let input =
        b"[Event \"x\"]\n[White \"y\"]\n[Black \"z\"]\n[Bad\n[FEN \"4k3/8/8/8/8/8/8/4K3 w - - 0 1\"]\n\n1. Kd2 *\n";
    let games = replay_with(input, stop_at_white);
    assert_eq!(games.len(), 1);
    assert_eq!(games[0], [tag("Event", "x"), tag("White", "y"), end_game(kings, None)]);
    let skip_at_fault = |event: &Event| match event {
        Event::PgnError(..) => Control::Skip,
        _ => Control::Continue,
    };
    let games = replay_with(input, skip_at_fault);
    assert_eq!(games[0].last(), Some(&end_game(kings, None)));
    assert_eq!(
        games[0].iter().filter(|event| matches!(event, Event::Tag(..))).count(),
        3
    );
}

/// The position after 1. e4 e5, traced by hand.
const AFTER_E4_E5: &str = "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq e6 0 2";

/// A move that converts to no legal move, or to several, is a fault with its ply, counted from 1 at the movetext's first move, a FEN start or not; the rest of the main line is skipped, the result still given, and the next game replayed.
#[test]
fn an_illegal_or_ambiguous_move_is_a_fault_with_its_ply() {
    let games = replay(include_bytes!("fixtures/replay/unplayable-moves.pgn"));
    assert_eq!(games.len(), 4);
    let illegal = |ply| {
        Event::Error(ReplayError::Move {
            ply,
            error: SanError::Illegal,
        })
    };
    assert_eq!(
        games[0][1..],
        [
            Event::Move {
                before: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".to_owned(),
                san: "e4".to_owned(),
                uci: "e2e4".to_owned()
            },
            Event::Move {
                before: "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1".to_owned(),
                san: "e5".to_owned(),
                uci: "e7e5".to_owned()
            },
            illegal(3),
            end_game(AFTER_E4_E5, Some(GameResult::WhiteWins)),
        ]
    );
    // Both knights, on b1 and f3, go to d2.
    let ambiguous = Event::Error(ReplayError::Move {
        ply: 5,
        error: SanError::Ambiguous,
    });
    assert_eq!(moves(&games[1]).len(), 4);
    assert_eq!(
        games[1][games[1].len() - 2..],
        [
            ambiguous,
            end_game(
                "rnbqkb1r/ppp1pppp/5n2/3p4/3P4/5N2/PPP1PPPP/RNBQKB1R w KQkq - 2 3",
                Some(GameResult::Unknown)
            )
        ]
    );
    let from_fen = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1";
    assert_eq!(
        games[2][2..],
        [illegal(1), end_game(from_fen, Some(GameResult::Unknown))]
    );
    assert_eq!(moves(&games[3]).len(), 1);
}

/// A handler answering `Skip` or `Stop` to a move it cannot play ends the game there: no result is read.
#[test]
fn skip_or_stop_after_an_unplayable_move_ends_the_game() {
    for control in [Control::Skip, Control::Stop] {
        let answer: fn(&Event) -> Control = match control {
            Control::Skip => |event| match event {
                Event::Error(_) => Control::Skip,
                _ => Control::Continue,
            },
            _ => |event| match event {
                Event::Error(_) => Control::Stop,
                _ => Control::Continue,
            },
        };
        let games = replay_with(b"1. e4 e5 2. Ke3 Nc6 1-0\n\n1. d4 *\n", answer);
        assert_eq!(games.len(), 2);
        assert_eq!(games[0].last(), Some(&end_game(AFTER_E4_E5, None)), "{control:?}");
        assert_eq!(moves(&games[1]).len(), 1);
    }
}
