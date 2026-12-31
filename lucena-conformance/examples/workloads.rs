//! The hot paths of `.claude/rules/performance.md`, and the import, each as one run to count the instructions of: `just performance <revision>` compares them with those of an earlier revision (`docs/performance.md`).
//!
//! `--list` names the workloads, one a line; a name runs that one. Each prints what it counted, so that its work is not optimised away and two revisions are seen to do the same.

use std::fmt::Write as _;
use std::hint::black_box;
use std::num::NonZeroUsize;
use std::ops::ControlFlow;
use std::process::ExitCode;

use edwards::{Control, GameResult, Reader, Replay, ReplayError, ReplayHandler, Visitor};
use lucena::{Bitboard, Move, Position, San, Uci};
use luigi::dispatcher::DispatchOptions;

/// The Chess Programming Wiki's six perft positions.
const POSITIONS: [&str; 6] = [
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
    "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
    "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
    "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
    "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
    "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
];

/// The corpus of the conformance tests: 14,280 games of FIDE events.
const CORPUS: &[u8] = include_bytes!("../tests/fixtures/sample.pgn");

/// How many times the short workloads go over the six positions.
const ROUNDS: usize = 5_000;

/// A name and the work it runs, which returns what it counted.
type Workload = (&'static str, fn() -> usize);

const WORKLOADS: [Workload; 19] = [
    ("perft-start", || perft(&position(0), 5)),
    ("perft-kiwipete", || perft(&position(1), 4)),
    ("legal-moves", || {
        over_moves(|_, chess_move| usize::from(black_box(chess_move).is_capture()))
    }),
    ("legal-moves-for-each", legal_moves_for_each),
    ("legal-moves-given", || {
        over_positions(|position| {
            let mut count = 0;
            let answer = position.try_for_each_legal_move(|chess_move| {
                black_box(chess_move);
                count += 1;
                ControlFlow::<()>::Continue(())
            });
            assert!(answer.is_continue(), "no move is answered with a break");
            count
        })
    }),
    ("legal-moves-one-origin", || {
        over_positions(|position| {
            let ours = position.board().by_color(position.side_to_move());
            ours.into_iter()
                .map(|origin| {
                    position
                        .legal_moves_within(Bitboard::from(black_box(origin)), Bitboard::FULL)
                        .iter()
                        .map(black_box)
                        .count()
                })
                .sum()
        })
    }),
    ("legal-moves-from", || {
        over_positions(|position| {
            let ours = position.board().by_color(position.side_to_move());
            ours.into_iter()
                .map(|origin| {
                    position
                        .legal_moves_from(black_box(origin))
                        .iter()
                        .map(black_box)
                        .count()
                })
                .sum()
        })
    }),
    ("legal-captures", || {
        over_positions(|position| position.legal_captures().iter().map(black_box).count())
    }),
    ("has-legal-move", || {
        over_positions(|position| usize::from(black_box(position.has_legal_move())))
    }),
    ("play-checked", || {
        over_moves(|position, chess_move| {
            usize::from(position.play(chess_move).is_ok_and(|next| next.halfmove_clock() == 0))
        })
    }),
    ("play-and-hash", || {
        over_moves(|position, chess_move| {
            let hash = position.play_unchecked(chess_move).zobrist().value();
            usize::from(black_box(hash) != 0)
        })
    }),
    ("san-write", || san_write(San::from_move)),
    ("san-write-without-suffix", || san_write(San::from_move_without_suffix)),
    ("san-read", || {
        over_texts(
            |position, chess_move| San::from_move(position, chess_move).to_string(),
            |position, text| San::parse(text).is_ok_and(|san| black_box(san.to_move(position)).is_ok()),
        )
    }),
    ("uci-read", || {
        over_texts(
            |_, chess_move| Uci::from_move(chess_move).to_string(),
            |position, text| Uci::parse(text).is_ok_and(|uci| black_box(uci.to_move(position)).is_ok()),
        )
    }),
    ("pgn-tokens", || read(Control::Continue)),
    ("pgn-tags", || read(Control::Skip)),
    ("pgn-replay", replay),
    ("import", import),
];

fn main() -> ExitCode {
    let name = std::env::args().nth(1).unwrap_or_default();
    if name == "--list" {
        for (name, _) in WORKLOADS {
            println!("{name}");
        }
        return ExitCode::SUCCESS;
    }
    let Some((_, work)) = WORKLOADS.iter().find(|(known, _)| *known == name) else {
        eprintln!("no workload is named {name:?}: see --list");
        return ExitCode::FAILURE;
    };
    println!("{}", work());
    ExitCode::SUCCESS
}

/// The position at `index` of [`POSITIONS`]; the starting one stands for a FEN lucena refuses, which the published counts would show.
fn position(index: usize) -> Position {
    Position::from_fen(black_box(POSITIONS[index])).unwrap_or_else(|_| Position::starting())
}

fn perft(position: &Position, depth: u32) -> usize {
    let moves = position.legal_moves();
    if depth <= 1 {
        return moves.len();
    }
    moves
        .iter()
        .map(|chess_move| perft(&position.play_unchecked(chess_move), depth - 1))
        .sum()
}

/// `work` on each of the six positions, round after round.
fn over_positions(work: impl Fn(&Position) -> usize) -> usize {
    let positions: Vec<Position> = (0..POSITIONS.len()).map(position).collect();
    (0..ROUNDS)
        .flat_map(|_| &positions)
        .map(|position| work(black_box(position)))
        .sum()
}

/// `work` on every legal move of the six positions, round after round.
fn over_moves(work: impl Fn(&Position, Move) -> usize) -> usize {
    let positions: Vec<Position> = (0..POSITIONS.len()).map(position).collect();
    let mut total = 0;
    for _ in 0..ROUNDS {
        for position in &positions {
            for chess_move in &position.legal_moves() {
                total += work(black_box(position), chess_move);
            }
        }
    }
    total
}

/// Every legal move of the six positions, taken by an iterator's method and not by a `for` loop.
fn legal_moves_for_each() -> usize {
    let positions: Vec<Position> = (0..POSITIONS.len()).map(position).collect();
    let mut captures = 0;
    for _ in 0..ROUNDS {
        for position in &positions {
            black_box(position).legal_moves().iter().for_each(|chess_move| {
                captures += usize::from(black_box(chess_move).is_capture());
            });
        }
    }
    captures
}

/// The SAN of every legal move of the six positions, given by `name` and written into one buffer.
fn san_write(name: impl Fn(&Position, Move) -> San) -> usize {
    let mut text = String::new();
    let positions: Vec<Position> = (0..POSITIONS.len()).map(position).collect();
    let mut written = 0;
    for _ in 0..ROUNDS {
        for position in &positions {
            for chess_move in &position.legal_moves() {
                text.clear();
                // Writing to a String never fails.
                let _ = write!(text, "{}", name(black_box(position), chess_move));
                written += text.len();
            }
        }
    }
    written
}

/// `read` on every legal move of the six positions as `write` writes it, prepared once.
fn over_texts(write: impl Fn(&Position, Move) -> String, read: impl Fn(&Position, &str) -> bool) -> usize {
    let texts: Vec<(Position, Vec<String>)> = (0..POSITIONS.len())
        .map(|index| {
            let position = position(index);
            let moves = position.legal_moves();
            let texts = moves.iter().map(|chess_move| write(&position, chess_move)).collect();
            (position, texts)
        })
        .collect();
    let mut total = 0;
    for _ in 0..ROUNDS {
        for (position, texts) in &texts {
            total += texts
                .iter()
                .filter(|text| read(black_box(position), black_box(text)))
                .count();
        }
    }
    total
}

/// Counts the events of a reading, its movetexts read or skipped.
struct Counting {
    movetext: Control,
    events: usize,
}

impl Visitor<'_> for Counting {
    type Output = ();

    fn tag(&mut self, name: &[u8], value: &[u8]) -> Control {
        self.events += black_box(name).len() + black_box(value).len();
        Control::Continue
    }

    fn begin_movetext(&mut self) -> Control {
        self.movetext
    }

    fn san(&mut self, san: San, _: &[u8]) -> Control {
        black_box(san);
        self.events += 1;
        Control::Continue
    }

    fn end_game(&mut self) {}
}

fn read(movetext: Control) -> usize {
    let mut counting = Counting { movetext, events: 0 };
    let mut reader = Reader::new(black_box(CORPUS));
    while reader.read_game(&mut counting).is_some() {}
    counting.events
}

/// Counts the moves a replay gives.
struct CountingMoves(usize);

impl ReplayHandler<'_> for CountingMoves {
    type Output = ();

    fn chess_move(&mut self, position: &Position, _: Move, _: San) -> Control {
        black_box(position);
        self.0 += 1;
        Control::Continue
    }

    fn error(&mut self, _: ReplayError) -> Control {
        Control::Continue
    }

    fn end_game(&mut self, _: &Position, _: Option<GameResult>) {}
}

fn replay() -> usize {
    let mut replay = Replay::new(CountingMoves(0));
    let mut reader = Reader::new(black_box(CORPUS));
    while reader.read_game(&mut replay).is_some() {}
    replay.handler().0
}

/// The import on one worker thread, whose instructions do not depend on which thread takes which chunk.
fn import() -> usize {
    let options = DispatchOptions::default().with_threads(NonZeroUsize::MIN);
    luigi::simplified_game_batches(CORPUS, options)
        .map(|batch| batch.games().len())
        .sum()
}
