//! The same work on lucena and other libraries, on the same machine (`docs/performance.md`): on lucena, shakmaty, chess and cozy-chess, perft of the starting position at depth 5 and of the Chess Programming Wiki's position 2 at depth 4, the legal moves of the wiki's six positions, and their moves played after a legality check, then both on thousands of distinct positions, whose branches a processor cannot learn by heart as it does those of six; on these, the moves played without a check, the captures alone, one square's moves alone, and whether there is any move; those of the six positions written as SAN, and read back from SAN and from UCI; on lucena and shakmaty, whose hashes agree, the Zobrist hash of the six positions and every legal move played with the new position's hash taken; and on edwards and pgn-reader, the corpus of the conformance tests read with a visitor touching every event, its tags read and its movetexts skipped, and every game's main line replayed, by lucena's `Replay` and by pgn-reader with shakmaty.
//!
//! Each library is used through its own public API, each perft counting the last level in bulk by the length of the legal move list, or of the sets of moves cozy-chess gives. shakmaty and pgn-reader are GPL-licensed and used here only (`.claude/rules/clean-room.md`).

#![expect(
    clippy::panic,
    reason = "a bench given a position a library refuses stops before timing, as a test fails"
)]

use core::ops::ControlFlow;
use std::collections::HashSet;
use std::fmt::Write as _;
use std::hint::black_box;
use std::str::FromStr;

use chess::{Board, ChessMove, MoveGen};
use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use lucena::{Position, San, Uci};
use pgn_reader::{Outcome, RawComment, RawTag, Skip};
use shakmaty::fen::Fen;
use shakmaty::san::SanPlus;
use shakmaty::uci::UciMove;
use shakmaty::zobrist::Zobrist64;
use shakmaty::{CastlingMode, Chess, EnPassantMode, Position as _};

/// The Chess Programming Wiki's six perft positions.
const POSITIONS: [&str; 6] = [
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
    "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
    "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
    "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
    "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
    "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
];

/// The number of legal moves of each of the six positions: their published perft counts at depth 1 (Chess Programming Wiki, "Perft Results"), checked before timing.
const LEGAL_MOVES: [usize; 6] = [20, 48, 14, 6, 44, 46];

/// The perfts compared, with their published counts (Chess Programming Wiki, "Perft Results"), checked before timing.
const PERFTS: [(&str, &str, u32, u64); 2] = [
    ("start-5", POSITIONS[0], 5, 4_865_609),
    ("kiwipete-4", POSITIONS[1], 4, 4_085_603),
];

fn lucena_position(fen: &str) -> Position {
    Position::from_fen(fen).unwrap_or_else(|error| panic!("lucena refuses {fen}: {error}"))
}

fn shakmaty_position(fen: &str) -> Chess {
    Fen::from_ascii(fen.as_bytes())
        .unwrap_or_else(|error| panic!("shakmaty cannot read {fen}: {error}"))
        .into_position(CastlingMode::Standard)
        .unwrap_or_else(|error| panic!("shakmaty refuses {fen}: {error}"))
}

fn chess_board(fen: &str) -> Board {
    Board::from_str(fen).unwrap_or_else(|error| panic!("chess refuses {fen}: {error}"))
}

fn cozy_board(fen: &str) -> cozy_chess::Board {
    cozy_chess::Board::from_fen(fen, false).unwrap_or_else(|error| panic!("cozy-chess refuses {fen}: {error}"))
}

fn count(length: usize) -> u64 {
    u64::try_from(length).unwrap_or(u64::MAX)
}

fn lucena_perft(position: &Position, depth: u32) -> u64 {
    let moves = position.legal_moves();
    if depth <= 1 {
        return count(moves.len());
    }
    moves
        .iter()
        .map(|chess_move| lucena_perft(&position.play_unchecked(chess_move), depth - 1))
        .sum()
}

fn shakmaty_perft(position: &Chess, depth: u32) -> u64 {
    let moves = position.legal_moves();
    if depth <= 1 {
        return count(moves.len());
    }
    moves
        .into_iter()
        .map(|chess_move| {
            let mut next = position.clone();
            next.play_unchecked(chess_move);
            shakmaty_perft(&next, depth - 1)
        })
        .sum()
}

fn chess_perft(board: &Board, depth: u32) -> u64 {
    let moves = MoveGen::new_legal(board);
    if depth <= 1 {
        return count(moves.len());
    }
    moves
        .map(|chess_move| chess_perft(&board.make_move_new(chess_move), depth - 1))
        .sum()
}

/// cozy-chess gives the legal moves in sets, one listener call each; the listener returns `false` to go on.
fn cozy_perft(board: &cozy_chess::Board, depth: u32) -> u64 {
    let mut leaves = 0;
    board.generate_moves(|moves| {
        if depth <= 1 {
            leaves += count(moves.len());
        } else {
            for chess_move in moves {
                let mut next = board.clone();
                next.play_unchecked(chess_move);
                leaves += cozy_perft(&next, depth - 1);
            }
        }
        false
    });
    leaves
}

/// Every legal move of a board of cozy-chess.
fn cozy_moves(board: &cozy_chess::Board) -> Vec<cozy_chess::Move> {
    let mut all = Vec::new();
    board.generate_moves(|moves| {
        all.extend(moves);
        false
    });
    all
}

fn perfts(criterion: &mut Criterion) {
    for (name, fen, depth, expected) in PERFTS {
        let mut group = criterion.benchmark_group(format!("perft/{name}"));
        group.sample_size(10);
        let lucena = lucena_position(fen);
        let shakmaty = shakmaty_position(fen);
        let chess = chess_board(fen);
        let cozy_chess = cozy_board(fen);
        assert_eq!(lucena_perft(&lucena, depth), expected, "lucena, {name}");
        assert_eq!(shakmaty_perft(&shakmaty, depth), expected, "shakmaty, {name}");
        assert_eq!(chess_perft(&chess, depth), expected, "chess, {name}");
        assert_eq!(cozy_perft(&cozy_chess, depth), expected, "cozy-chess, {name}");
        group.bench_function("lucena", |bencher| {
            bencher.iter(|| lucena_perft(black_box(&lucena), depth));
        });
        group.bench_function("shakmaty", |bencher| {
            bencher.iter(|| shakmaty_perft(black_box(&shakmaty), depth));
        });
        group.bench_function("chess", |bencher| {
            bencher.iter(|| chess_perft(black_box(&chess), depth));
        });
        group.bench_function("cozy-chess", |bencher| {
            bencher.iter(|| cozy_perft(black_box(&cozy_chess), depth));
        });
        group.finish();
    }
}

/// Every legal move of the six positions, produced in full: lucena's list, walked by a `for` loop and by `for_each`, shakmaty's, and every move of chess's and cozy-chess's generators. Each library's counts are checked before timing.
fn legal_moves(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("legal_moves/six-positions");
    let lucena: Vec<Position> = POSITIONS.iter().map(|fen| lucena_position(fen)).collect();
    let shakmaty: Vec<Chess> = POSITIONS.iter().map(|fen| shakmaty_position(fen)).collect();
    let chess: Vec<Board> = POSITIONS.iter().map(|fen| chess_board(fen)).collect();
    let cozy_chess: Vec<cozy_chess::Board> = POSITIONS.iter().map(|fen| cozy_board(fen)).collect();
    for (index, expected) in LEGAL_MOVES.into_iter().enumerate() {
        let fen = POSITIONS[index];
        assert_eq!(lucena[index].legal_moves().len(), expected, "lucena, {fen}");
        assert_eq!(shakmaty[index].legal_moves().len(), expected, "shakmaty, {fen}");
        assert_eq!(MoveGen::new_legal(&chess[index]).count(), expected, "chess, {fen}");
        assert_eq!(cozy_moves(&cozy_chess[index]).len(), expected, "cozy-chess, {fen}");
    }
    group.bench_function("lucena", |bencher| {
        bencher.iter(|| {
            for position in black_box(&lucena) {
                for chess_move in &position.legal_moves() {
                    black_box(chess_move);
                }
            }
        });
    });
    group.bench_function("lucena-for-each", |bencher| {
        bencher.iter(|| {
            for position in black_box(&lucena) {
                position.legal_moves().iter().for_each(|chess_move| {
                    black_box(chess_move);
                });
            }
        });
    });
    group.bench_function("lucena-given", |bencher| {
        bencher.iter(|| {
            for position in black_box(&lucena) {
                let answer = position.try_for_each_legal_move(|chess_move| {
                    black_box(chess_move);
                    ControlFlow::<()>::Continue(())
                });
                let _ = black_box(answer);
            }
        });
    });
    group.bench_function("shakmaty", |bencher| {
        bencher.iter(|| {
            for position in black_box(&shakmaty) {
                black_box(position.legal_moves());
            }
        });
    });
    group.bench_function("chess", |bencher| {
        bencher.iter(|| {
            for board in black_box(&chess) {
                for chess_move in MoveGen::new_legal(board) {
                    black_box(chess_move);
                }
            }
        });
    });
    group.bench_function("cozy-chess", |bencher| {
        bencher.iter(|| {
            for board in black_box(&cozy_chess) {
                board.generate_moves(|moves| {
                    for chess_move in moves {
                        black_box(chess_move);
                    }
                    false
                });
            }
        });
    });
    group.finish();
}

/// Every legal move of the six positions played after a legality check, as a move from outside (typed, read from a file) is played.
fn play_checked(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("play_checked/six-positions");
    let lucena: Vec<(Position, Vec<lucena::Move>)> = POSITIONS
        .iter()
        .map(|fen| {
            let position = lucena_position(fen);
            let moves = position.legal_moves().iter().collect();
            (position, moves)
        })
        .collect();
    let shakmaty: Vec<(Chess, Vec<shakmaty::Move>)> = POSITIONS
        .iter()
        .map(|fen| {
            let position = shakmaty_position(fen);
            let moves = position.legal_moves().into_iter().collect();
            (position, moves)
        })
        .collect();
    let chess: Vec<(Board, Vec<chess::ChessMove>)> = POSITIONS
        .iter()
        .map(|fen| {
            let board = chess_board(fen);
            let moves = MoveGen::new_legal(&board).collect();
            (board, moves)
        })
        .collect();
    let cozy_chess: Vec<(cozy_chess::Board, Vec<cozy_chess::Move>)> = POSITIONS
        .iter()
        .map(|fen| {
            let board = cozy_board(fen);
            let moves = cozy_moves(&board);
            (board, moves)
        })
        .collect();
    group.bench_function("lucena", |bencher| {
        bencher.iter(|| {
            for (position, moves) in black_box(&lucena) {
                for chess_move in moves {
                    black_box(position.play(*chess_move)).ok();
                }
            }
        });
    });
    group.bench_function("shakmaty", |bencher| {
        bencher.iter(|| {
            for (position, moves) in black_box(&shakmaty) {
                for chess_move in moves {
                    black_box(position.clone().play(*chess_move)).ok();
                }
            }
        });
    });
    group.bench_function("chess", |bencher| {
        bencher.iter(|| {
            for (board, moves) in black_box(&chess) {
                for chess_move in moves {
                    if board.legal(*chess_move) {
                        black_box(board.make_move_new(*chess_move));
                    }
                }
            }
        });
    });
    group.bench_function("cozy-chess", |bencher| {
        bencher.iter(|| {
            for (board, moves) in black_box(&cozy_chess) {
                for chess_move in moves {
                    if board.is_legal(*chess_move) {
                        let mut next = board.clone();
                        next.play_unchecked(*chess_move);
                        black_box(next);
                    }
                }
            }
        });
    });
    group.finish();
}

/// The number of distinct positions compared.
const DISTINCT_POSITIONS: usize = 8_192;

/// The most plies played in a random game the distinct positions are taken from.
const PLIES: usize = 60;

/// A xorshift generator from a fixed seed: the games are the same at every run.
struct Generator(u64);

impl Generator {
    fn below(&mut self, bound: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % count(bound)).unwrap_or_default()
    }

    fn shuffle<Item>(&mut self, items: &mut [Item]) {
        for last in (1..items.len()).rev() {
            items.swap(last, self.below(last + 1));
        }
    }
}

/// Positions of one library, each with its legal moves.
type WithMoves<Position, Move> = Vec<(Position, Vec<Move>)>;

/// The same distinct positions in each library, each with the same legal moves in the same shuffled order, as a program meets moves from outside.
#[derive(Default)]
struct Distinct {
    lucena: WithMoves<Position, lucena::Move>,
    shakmaty: WithMoves<Chess, shakmaty::Move>,
    chess: WithMoves<Board, ChessMove>,
    cozy_chess: WithMoves<cozy_chess::Board, cozy_chess::Move>,
    moves: usize,
}

/// The positions of random games from the wiki's six, each kept once. Every library reads each position from lucena's FEN and each move from its UCI; it is checked to count as many legal moves as lucena and to accept each of them.
fn distinct() -> Distinct {
    let mut generator = Generator(0x9E37_79B9_7F4A_7C15);
    let mut seen = HashSet::new();
    let mut distinct = Distinct::default();
    for start in POSITIONS.iter().cycle() {
        let mut position = lucena_position(start);
        for _ in 0..PLIES {
            let mut moves: Vec<lucena::Move> = position.legal_moves().iter().collect();
            if moves.is_empty() {
                break;
            }
            generator.shuffle(&mut moves);
            let next = position.play_unchecked(moves[generator.below(moves.len())]);
            if seen.insert(position.zobrist().value()) {
                distinct.push(position, moves);
                if distinct.lucena.len() == DISTINCT_POSITIONS {
                    return distinct;
                }
            }
            position = next;
        }
    }
    distinct
}

impl Distinct {
    fn push(&mut self, position: Position, moves: Vec<lucena::Move>) {
        let fen = position.fen().to_string();
        let shakmaty = shakmaty_position(&fen);
        let chess = chess_board(&fen);
        let cozy_chess = cozy_board(&fen);
        assert_eq!(shakmaty.legal_moves().len(), moves.len(), "shakmaty, {fen}");
        assert_eq!(MoveGen::new_legal(&chess).count(), moves.len(), "chess, {fen}");
        assert_eq!(cozy_moves(&cozy_chess).len(), moves.len(), "cozy-chess, {fen}");
        let (mut shakmaty_moves, mut chess_moves, mut cozy_moves) = (Vec::new(), Vec::new(), Vec::new());
        for chess_move in &moves {
            let uci = Uci::from_move(*chess_move).to_string();
            shakmaty_moves.push(
                UciMove::from_ascii(uci.as_bytes())
                    .ok()
                    .and_then(|read| read.to_move(&shakmaty).ok())
                    .unwrap_or_else(|| panic!("shakmaty refuses {uci} at {fen}")),
            );
            chess_moves.push(
                ChessMove::from_str(&uci)
                    .ok()
                    .filter(|read| chess.legal(*read))
                    .unwrap_or_else(|| panic!("chess refuses {uci} at {fen}")),
            );
            cozy_moves.push(
                cozy_chess::util::parse_uci_move(&cozy_chess, &uci)
                    .ok()
                    .filter(|read| cozy_chess.is_legal(*read))
                    .unwrap_or_else(|| panic!("cozy-chess refuses {uci} at {fen}")),
            );
        }
        self.moves += moves.len();
        self.lucena.push((position, moves));
        self.shakmaty.push((shakmaty, shakmaty_moves));
        self.chess.push((chess, chess_moves));
        self.cozy_chess.push((cozy_chess, cozy_moves));
    }
}

/// Every legal move of the distinct positions, produced in full as on the six; lucena's list walked by a `for` loop, and by `for_each`. The throughput counts positions.
fn legal_moves_of_distinct_positions(criterion: &mut Criterion, distinct: &Distinct) {
    let mut group = criterion.benchmark_group("legal_moves/distinct-positions");
    group.sample_size(30);
    group.throughput(Throughput::Elements(count(distinct.lucena.len())));
    group.bench_function("lucena", |bencher| {
        bencher.iter(|| {
            for (position, _) in black_box(&distinct.lucena) {
                for chess_move in &position.legal_moves() {
                    black_box(chess_move);
                }
            }
        });
    });
    group.bench_function("lucena-for-each", |bencher| {
        bencher.iter(|| {
            for (position, _) in black_box(&distinct.lucena) {
                position.legal_moves().iter().for_each(|chess_move| {
                    black_box(chess_move);
                });
            }
        });
    });
    group.bench_function("lucena-given", |bencher| {
        bencher.iter(|| {
            for (position, _) in black_box(&distinct.lucena) {
                let answer = position.try_for_each_legal_move(|chess_move| {
                    black_box(chess_move);
                    ControlFlow::<()>::Continue(())
                });
                let _ = black_box(answer);
            }
        });
    });
    group.bench_function("shakmaty", |bencher| {
        bencher.iter(|| {
            for (position, _) in black_box(&distinct.shakmaty) {
                black_box(position.legal_moves());
            }
        });
    });
    group.bench_function("chess", |bencher| {
        bencher.iter(|| {
            for (board, _) in black_box(&distinct.chess) {
                for chess_move in MoveGen::new_legal(board) {
                    black_box(chess_move);
                }
            }
        });
    });
    group.bench_function("cozy-chess", |bencher| {
        bencher.iter(|| {
            for (board, _) in black_box(&distinct.cozy_chess) {
                board.generate_moves(|moves| {
                    for chess_move in moves {
                        black_box(chess_move);
                    }
                    false
                });
            }
        });
    });
    group.finish();
}

/// Every legal move of the distinct positions played after a legality check, as on the six. The throughput counts moves.
fn play_checked_on_distinct_positions(criterion: &mut Criterion, distinct: &Distinct) {
    let mut group = criterion.benchmark_group("play_checked/distinct-positions");
    group.sample_size(20);
    group.throughput(Throughput::Elements(count(distinct.moves)));
    group.bench_function("lucena", |bencher| {
        bencher.iter(|| {
            for (position, moves) in black_box(&distinct.lucena) {
                for chess_move in moves {
                    black_box(position.play(*chess_move)).ok();
                }
            }
        });
    });
    group.bench_function("shakmaty", |bencher| {
        bencher.iter(|| {
            for (position, moves) in black_box(&distinct.shakmaty) {
                for chess_move in moves {
                    black_box(position.clone().play(*chess_move)).ok();
                }
            }
        });
    });
    group.bench_function("chess", |bencher| {
        bencher.iter(|| {
            for (board, moves) in black_box(&distinct.chess) {
                for chess_move in moves {
                    if board.legal(*chess_move) {
                        black_box(board.make_move_new(*chess_move));
                    }
                }
            }
        });
    });
    group.bench_function("cozy-chess", |bencher| {
        bencher.iter(|| {
            for (board, moves) in black_box(&distinct.cozy_chess) {
                for chess_move in moves {
                    if board.is_legal(*chess_move) {
                        let mut next = board.clone();
                        next.play_unchecked(*chess_move);
                        black_box(next);
                    }
                }
            }
        });
    });
    group.finish();
}

/// Every legal move of the distinct positions played without a check, as a program plays a move it knows to be legal: on a copy of the position, which lucena and chess return and shakmaty and cozy-chess change in place. The throughput counts moves.
fn play_unchecked_on_distinct_positions(criterion: &mut Criterion, distinct: &Distinct) {
    let mut group = criterion.benchmark_group("play_unchecked/distinct-positions");
    group.sample_size(20);
    group.throughput(Throughput::Elements(count(distinct.moves)));
    group.bench_function("lucena", |bencher| {
        bencher.iter(|| {
            for (position, moves) in black_box(&distinct.lucena) {
                for chess_move in moves {
                    black_box(position.play_unchecked(*chess_move));
                }
            }
        });
    });
    group.bench_function("shakmaty", |bencher| {
        bencher.iter(|| {
            for (position, moves) in black_box(&distinct.shakmaty) {
                for chess_move in moves {
                    let mut next = position.clone();
                    next.play_unchecked(*chess_move);
                    black_box(next);
                }
            }
        });
    });
    group.bench_function("chess", |bencher| {
        bencher.iter(|| {
            for (board, moves) in black_box(&distinct.chess) {
                for chess_move in moves {
                    black_box(board.make_move_new(*chess_move));
                }
            }
        });
    });
    group.bench_function("cozy-chess", |bencher| {
        bencher.iter(|| {
            for (board, moves) in black_box(&distinct.cozy_chess) {
                for chess_move in moves {
                    let mut next = board.clone();
                    next.play_unchecked(*chess_move);
                    black_box(next);
                }
            }
        });
    });
    group.finish();
}

/// The moves taking a piece on their destination, at each distinct position, each library's way: lucena generates its captures alone and shakmaty lists its own, both en passant included, and chess and cozy-chess keep the destinations the opponent holds; `lucena-filtered` filters lucena's moves instead. The counts are checked against lucena's before timing. The throughput counts positions.
fn captures_of_distinct_positions(criterion: &mut Criterion, distinct: &Distinct) {
    for (index, (position, moves)) in distinct.lucena.iter().enumerate() {
        let en_passant = moves.iter().filter(|chess_move| chess_move.is_en_passant()).count();
        let captures = moves.iter().filter(|chess_move| chess_move.is_capture()).count() - en_passant;
        let fen = position.fen();
        assert_eq!(position.legal_captures().len(), captures + en_passant, "lucena, {fen}");
        assert_eq!(
            distinct.shakmaty[index].0.capture_moves().len(),
            captures + en_passant,
            "shakmaty, {fen}"
        );
        assert_eq!(
            chess_captures(&distinct.chess[index].0).count(),
            captures,
            "chess, {fen}"
        );
        let mut cozy_captures = 0;
        cozy_captures_of(&distinct.cozy_chess[index].0, |_| cozy_captures += 1);
        assert_eq!(cozy_captures, captures, "cozy-chess, {fen}");
    }
    let mut group = criterion.benchmark_group("captures/distinct-positions");
    group.sample_size(30);
    group.throughput(Throughput::Elements(count(distinct.lucena.len())));
    group.bench_function("lucena", |bencher| {
        bencher.iter(|| {
            for (position, _) in black_box(&distinct.lucena) {
                position.legal_captures().iter().for_each(|chess_move| {
                    black_box(chess_move);
                });
            }
        });
    });
    group.bench_function("lucena-filtered", |bencher| {
        bencher.iter(|| {
            for (position, _) in black_box(&distinct.lucena) {
                position
                    .legal_moves()
                    .iter()
                    .filter(|chess_move| chess_move.is_capture())
                    .for_each(|chess_move| {
                        black_box(chess_move);
                    });
            }
        });
    });
    group.bench_function("shakmaty", |bencher| {
        bencher.iter(|| {
            for (position, _) in black_box(&distinct.shakmaty) {
                black_box(position.capture_moves());
            }
        });
    });
    group.bench_function("chess", |bencher| {
        bencher.iter(|| {
            for (board, _) in black_box(&distinct.chess) {
                for chess_move in chess_captures(board) {
                    black_box(chess_move);
                }
            }
        });
    });
    group.bench_function("cozy-chess", |bencher| {
        bencher.iter(|| {
            for (board, _) in black_box(&distinct.cozy_chess) {
                cozy_captures_of(board, |chess_move| {
                    black_box(chess_move);
                });
            }
        });
    });
    group.finish();
}

/// chess's moves to the squares the opponent holds.
fn chess_captures(board: &Board) -> MoveGen {
    let mut moves = MoveGen::new_legal(board);
    moves.set_iterator_mask(*board.color_combined(!board.side_to_move()));
    moves
}

/// cozy-chess's moves to the squares the opponent holds.
fn cozy_captures_of(board: &cozy_chess::Board, mut each: impl FnMut(cozy_chess::Move)) {
    let opponents = board.colors(!board.side_to_move());
    board.generate_moves(|mut moves| {
        // Its castling goes to a rook of the side to move, never to an opponent.
        moves.to &= opponents;
        for chess_move in moves {
            each(chess_move);
        }
        false
    });
}

/// Checks that every way of asking for the moves of one square, at each distinct position, gives as many as lucena's legal moves hold.
fn check_moves_of_one_square(
    distinct: &Distinct,
    origins: &[lucena::Square],
    shakmaty_origins: &[shakmaty::Square],
    cozy_origins: &[cozy_chess::Square],
) {
    for (index, (position, moves)) in distinct.lucena.iter().enumerate() {
        let expected = moves
            .iter()
            .filter(|chess_move| chess_move.origin() == origins[index])
            .count();
        let within = position.legal_moves_within(lucena::Bitboard::from(origins[index]), lucena::Bitboard::FULL);
        assert_eq!(within.len(), expected, "lucena-list, {}", position.fen());
        let from = position.legal_moves_from(origins[index]);
        assert_eq!(from.len(), expected, "lucena, {}", position.fen());
        let mut found = 0;
        distinct.cozy_chess[index]
            .0
            .generate_moves_for(cozy_origins[index].bitboard(), |moves| {
                found += moves.len();
                false
            });
        assert_eq!(found, expected, "cozy-chess, {}", position.fen());
        let shakmaty_moves = distinct.shakmaty[index].0.legal_moves();
        let shakmaty_found = shakmaty_moves
            .iter()
            .filter(|chess_move| chess_move.from() == Some(shakmaty_origins[index]))
            .count();
        assert_eq!(shakmaty_found, expected, "shakmaty, {}", position.fen());
    }
}

/// The legal moves from one square that has some, at each distinct position, each library's way: lucena and cozy-chess generate that piece's alone, `lucena-list` as a list, and the others filter all their moves, as `lucena-filtered` does. The counts are checked against lucena's before timing. The throughput counts positions.
fn moves_of_one_square(criterion: &mut Criterion, distinct: &Distinct) {
    let origins: Vec<lucena::Square> = distinct.lucena.iter().map(|(_, moves)| moves[0].origin()).collect();
    let shakmaty_origins: Vec<shakmaty::Square> = origins
        .iter()
        .map(|origin| shakmaty::Square::new(u32::from(origin.index())))
        .collect();
    let chess_origins: Vec<chess::Square> = distinct.chess.iter().map(|(_, moves)| moves[0].get_source()).collect();
    let cozy_origins: Vec<cozy_chess::Square> = distinct.cozy_chess.iter().map(|(_, moves)| moves[0].from).collect();
    check_moves_of_one_square(distinct, &origins, &shakmaty_origins, &cozy_origins);
    let mut group = criterion.benchmark_group("one_square/distinct-positions");
    group.sample_size(30);
    group.throughput(Throughput::Elements(count(distinct.lucena.len())));
    group.bench_function("lucena", |bencher| {
        bencher.iter(|| {
            for ((position, _), origin) in black_box(&distinct.lucena).iter().zip(&origins) {
                position.legal_moves_from(*origin).iter().for_each(|chess_move| {
                    black_box(chess_move);
                });
            }
        });
    });
    group.bench_function("lucena-list", |bencher| {
        bencher.iter(|| {
            for ((position, _), origin) in black_box(&distinct.lucena).iter().zip(&origins) {
                position
                    .legal_moves_within(lucena::Bitboard::from(*origin), lucena::Bitboard::FULL)
                    .iter()
                    .for_each(|chess_move| {
                        black_box(chess_move);
                    });
            }
        });
    });
    group.bench_function("lucena-filtered", |bencher| {
        bencher.iter(|| {
            for ((position, _), origin) in black_box(&distinct.lucena).iter().zip(&origins) {
                position
                    .legal_moves()
                    .iter()
                    .filter(|chess_move| chess_move.origin() == *origin)
                    .for_each(|chess_move| {
                        black_box(chess_move);
                    });
            }
        });
    });
    group.bench_function("shakmaty", |bencher| {
        bencher.iter(|| {
            for ((position, _), origin) in black_box(&distinct.shakmaty).iter().zip(&shakmaty_origins) {
                for chess_move in position
                    .legal_moves()
                    .iter()
                    .filter(|chess_move| chess_move.from() == Some(*origin))
                {
                    black_box(chess_move);
                }
            }
        });
    });
    group.bench_function("chess", |bencher| {
        bencher.iter(|| {
            for ((board, _), origin) in black_box(&distinct.chess).iter().zip(&chess_origins) {
                for chess_move in MoveGen::new_legal(board).filter(|chess_move| chess_move.get_source() == *origin) {
                    black_box(chess_move);
                }
            }
        });
    });
    group.bench_function("cozy-chess", |bencher| {
        bencher.iter(|| {
            for ((board, _), origin) in black_box(&distinct.cozy_chess).iter().zip(&cozy_origins) {
                board.generate_moves_for(origin.bitboard(), |moves| {
                    for chess_move in moves {
                        black_box(chess_move);
                    }
                    false
                });
            }
        });
    });
    group.finish();
}

/// Whether each distinct position has a legal move, the question behind checkmate and stalemate: lucena and cozy-chess stop at the first piece that has one, the others generate every piece's, as `lucena-list` does. The throughput counts positions.
fn any_move_of_distinct_positions(criterion: &mut Criterion, distinct: &Distinct) {
    let mut group = criterion.benchmark_group("any_move/distinct-positions");
    group.sample_size(30);
    group.throughput(Throughput::Elements(count(distinct.lucena.len())));
    group.bench_function("lucena", |bencher| {
        bencher.iter(|| {
            for (position, _) in black_box(&distinct.lucena) {
                black_box(position.has_legal_move());
            }
        });
    });
    group.bench_function("lucena-list", |bencher| {
        bencher.iter(|| {
            for (position, _) in black_box(&distinct.lucena) {
                black_box(position.legal_moves().is_empty());
            }
        });
    });
    group.bench_function("shakmaty", |bencher| {
        bencher.iter(|| {
            for (position, _) in black_box(&distinct.shakmaty) {
                black_box(position.legal_moves().is_empty());
            }
        });
    });
    group.bench_function("chess", |bencher| {
        bencher.iter(|| {
            for (board, _) in black_box(&distinct.chess) {
                black_box(MoveGen::new_legal(board).len() == 0);
            }
        });
    });
    group.bench_function("cozy-chess", |bencher| {
        bencher.iter(|| {
            for (board, _) in black_box(&distinct.cozy_chess) {
                black_box(board.generate_moves(|_| true));
            }
        });
    });
    group.finish();
}

fn distinct_positions(criterion: &mut Criterion) {
    let distinct = distinct();
    legal_moves_of_distinct_positions(criterion, &distinct);
    play_checked_on_distinct_positions(criterion, &distinct);
    play_unchecked_on_distinct_positions(criterion, &distinct);
    captures_of_distinct_positions(criterion, &distinct);
    moves_of_one_square(criterion, &distinct);
    any_move_of_distinct_positions(criterion, &distinct);
}

/// Each legal move of a position as one library's move, with its SAN and its UCI.
type Notated<Position, Move> = Vec<(Position, Vec<(Move, String, String)>)>;

/// A position of each library with each legal move as that library's move, its SAN and its UCI, prepared before timing and checked to convert back to the move in each library.
struct Prepared {
    lucena: Notated<Position, lucena::Move>,
    shakmaty: Notated<Chess, shakmaty::Move>,
    chess: Notated<Board, ChessMove>,
    cozy_chess: Notated<cozy_chess::Board, cozy_chess::Move>,
}

fn prepared() -> Prepared {
    let mut prepared = Prepared {
        lucena: Vec::new(),
        shakmaty: Vec::new(),
        chess: Vec::new(),
        cozy_chess: Vec::new(),
    };
    for fen in POSITIONS {
        let lucena = lucena_position(fen);
        let shakmaty = shakmaty_position(fen);
        let chess = chess_board(fen);
        let cozy_chess = cozy_board(fen);
        let (mut lucena_moves, mut shakmaty_moves, mut chess_moves) = (Vec::new(), Vec::new(), Vec::new());
        let mut cozy_moves = Vec::new();
        for chess_move in &lucena.legal_moves() {
            let san = San::from_move(&lucena, chess_move).to_string();
            let uci = Uci::from_move(chess_move).to_string();
            let shakmaty_move = UciMove::from_ascii(uci.as_bytes())
                .ok()
                .and_then(|read| read.to_move(&shakmaty).ok())
                .unwrap_or_else(|| panic!("shakmaty refuses {uci} at {fen}"));
            assert_eq!(
                SanPlus::from_move(shakmaty.clone(), shakmaty_move).to_string(),
                san,
                "at {fen}"
            );
            let shakmaty_san = SanPlus::from_ascii(san.as_bytes())
                .ok()
                .and_then(|read| read.san.to_move(&shakmaty).ok());
            assert_eq!(
                shakmaty_san,
                Some(shakmaty_move),
                "shakmaty's reading of {san} at {fen}"
            );
            let chess_move_of_chess =
                ChessMove::from_str(&uci).unwrap_or_else(|error| panic!("chess refuses {uci}: {error}"));
            assert!(chess.legal(chess_move_of_chess), "chess refuses {uci} at {fen}");
            // chess refuses the promotions with capture d7xc8 of position 5 (docs/performance.md); any other SAN it reads to the move.
            match ChessMove::from_san(&chess, &san) {
                Ok(read) => assert_eq!(read, chess_move_of_chess, "chess's reading of {san} at {fen}"),
                Err(_) => assert!(san.starts_with("dxc8="), "chess refuses {san} at {fen}"),
            }
            let cozy_move = cozy_chess::util::parse_uci_move(&cozy_chess, &uci)
                .ok()
                .filter(|read| cozy_chess.is_legal(*read))
                .unwrap_or_else(|| panic!("cozy-chess refuses {uci} at {fen}"));
            assert_eq!(
                cozy_chess::util::display_san_move(&cozy_chess, cozy_move).to_string(),
                san,
                "cozy-chess's SAN of {uci} at {fen}"
            );
            assert_eq!(
                cozy_chess::util::parse_san_move(&cozy_chess, &san).ok(),
                Some(cozy_move),
                "cozy-chess's reading of {san} at {fen}"
            );
            cozy_moves.push((cozy_move, san.clone(), uci.clone()));
            lucena_moves.push((chess_move, san.clone(), uci.clone()));
            shakmaty_moves.push((shakmaty_move, san.clone(), uci.clone()));
            chess_moves.push((chess_move_of_chess, san, uci));
        }
        prepared.lucena.push((lucena, lucena_moves));
        prepared.shakmaty.push((shakmaty, shakmaty_moves));
        prepared.chess.push((chess, chess_moves));
        prepared.cozy_chess.push((cozy_chess, cozy_moves));
    }
    prepared
}

/// Every legal move of the six positions written as SAN with its suffix, into one buffer cleared before each move, and by lucena and shakmaty without its suffix too, which cozy-chess always writes. chess has no SAN writer.
fn san_from_move(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("san_from_move/six-positions");
    let prepared = prepared();
    let mut text = String::with_capacity(16);
    group.bench_function("lucena", |bencher| {
        bencher.iter(|| {
            for (position, moves) in black_box(&prepared.lucena) {
                for (chess_move, _, _) in moves {
                    text.clear();
                    write!(text, "{}", San::from_move(position, *chess_move)).ok();
                    black_box(&text);
                }
            }
        });
    });
    group.bench_function("lucena-without-suffix", |bencher| {
        bencher.iter(|| {
            for (position, moves) in black_box(&prepared.lucena) {
                for (chess_move, _, _) in moves {
                    text.clear();
                    write!(text, "{}", San::from_move_without_suffix(position, *chess_move)).ok();
                    black_box(&text);
                }
            }
        });
    });
    group.bench_function("shakmaty", |bencher| {
        bencher.iter(|| {
            for (position, moves) in black_box(&prepared.shakmaty) {
                for (chess_move, _, _) in moves {
                    text.clear();
                    write!(text, "{}", SanPlus::from_move(position.clone(), *chess_move)).ok();
                    black_box(&text);
                }
            }
        });
    });
    group.bench_function("shakmaty-without-suffix", |bencher| {
        bencher.iter(|| {
            for (position, moves) in black_box(&prepared.shakmaty) {
                for (chess_move, _, _) in moves {
                    text.clear();
                    write!(text, "{}", shakmaty::san::San::from_move(position, *chess_move)).ok();
                    black_box(&text);
                }
            }
        });
    });
    group.bench_function("cozy-chess", |bencher| {
        bencher.iter(|| {
            for (board, moves) in black_box(&prepared.cozy_chess) {
                for (chess_move, _, _) in moves {
                    text.clear();
                    write!(text, "{}", cozy_chess::util::display_san_move(board, *chess_move)).ok();
                    black_box(&text);
                }
            }
        });
    });
    group.finish();
}

/// The SAN of every legal move of the six positions, prepared before timing, read and converted to the move.
fn san_to_move(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("san_to_move/six-positions");
    let prepared = prepared();
    group.bench_function("lucena", |bencher| {
        bencher.iter(|| {
            for (position, moves) in black_box(&prepared.lucena) {
                for (_, san, _) in moves {
                    black_box(San::parse(san).ok().and_then(|read| read.to_move(position).ok()));
                }
            }
        });
    });
    group.bench_function("shakmaty", |bencher| {
        bencher.iter(|| {
            for (position, moves) in black_box(&prepared.shakmaty) {
                for (_, san, _) in moves {
                    black_box(
                        SanPlus::from_ascii(san.as_bytes())
                            .ok()
                            .and_then(|read| read.san.to_move(position).ok()),
                    );
                }
            }
        });
    });
    group.bench_function("chess", |bencher| {
        bencher.iter(|| {
            for (board, moves) in black_box(&prepared.chess) {
                for (_, san, _) in moves {
                    black_box(ChessMove::from_san(board, san).ok());
                }
            }
        });
    });
    group.bench_function("cozy-chess", |bencher| {
        bencher.iter(|| {
            for (board, moves) in black_box(&prepared.cozy_chess) {
                for (_, san, _) in moves {
                    black_box(cozy_chess::util::parse_san_move(board, san).ok());
                }
            }
        });
    });
    group.finish();
}

/// The UCI of every legal move of the six positions, prepared before timing, read and converted to a legal move.
fn uci_to_move(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("uci_to_move/six-positions");
    let prepared = prepared();
    group.bench_function("lucena", |bencher| {
        bencher.iter(|| {
            for (position, moves) in black_box(&prepared.lucena) {
                for (_, _, uci) in moves {
                    black_box(Uci::parse(uci).ok().and_then(|read| read.to_move(position).ok()));
                }
            }
        });
    });
    group.bench_function("shakmaty", |bencher| {
        bencher.iter(|| {
            for (position, moves) in black_box(&prepared.shakmaty) {
                for (_, _, uci) in moves {
                    black_box(
                        UciMove::from_ascii(uci.as_bytes())
                            .ok()
                            .and_then(|read| read.to_move(position).ok()),
                    );
                }
            }
        });
    });
    group.bench_function("chess", |bencher| {
        bencher.iter(|| {
            for (board, moves) in black_box(&prepared.chess) {
                for (_, _, uci) in moves {
                    black_box(ChessMove::from_str(uci).ok().filter(|read| board.legal(*read)));
                }
            }
        });
    });
    group.bench_function("cozy-chess", |bencher| {
        bencher.iter(|| {
            for (board, moves) in black_box(&prepared.cozy_chess) {
                for (_, _, uci) in moves {
                    black_box(
                        cozy_chess::util::parse_uci_move(board, uci)
                            .ok()
                            .filter(|read| board.is_legal(*read)),
                    );
                }
            }
        });
    });
    group.finish();
}

/// shakmaty's hash of a position on the PolyGlot table, the en passant file counted when the capture is legal, as lucena's.
fn shakmaty_zobrist(position: &Chess) -> u64 {
    position.zobrist_hash::<Zobrist64>(EnPassantMode::Legal).0
}

/// The hash of each of the six positions, each library's way: lucena reads the hash its position keeps, shakmaty computes it from the board. Checked equal before timing.
fn zobrist(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("zobrist/six-positions");
    let lucena: Vec<Position> = POSITIONS.iter().map(|fen| lucena_position(fen)).collect();
    let shakmaty: Vec<Chess> = POSITIONS.iter().map(|fen| shakmaty_position(fen)).collect();
    for (position, reference) in lucena.iter().zip(&shakmaty) {
        assert_eq!(
            position.zobrist().value(),
            shakmaty_zobrist(reference),
            "{}",
            position.fen()
        );
    }
    group.bench_function("lucena", |bencher| {
        bencher.iter(|| {
            for position in black_box(&lucena) {
                black_box(position.zobrist());
            }
        });
    });
    group.bench_function("shakmaty", |bencher| {
        bencher.iter(|| {
            for position in black_box(&shakmaty) {
                black_box(position.zobrist_hash::<Zobrist64>(EnPassantMode::Legal));
            }
        });
    });
    group.finish();
}

/// shakmaty's hash after a move, its way: the hash updated from the move, or, for a move whose update it leaves to the caller (a double pawn push), the new position's hash from scratch.
fn shakmaty_zobrist_after(position: &Chess, hash: Zobrist64, chess_move: shakmaty::Move, next: &Chess) -> Zobrist64 {
    position
        .update_zobrist_hash(hash, chess_move, EnPassantMode::Legal)
        .unwrap_or_else(|| next.zobrist_hash(EnPassantMode::Legal))
}

/// Every legal move of the six positions played and the new position's hash taken, each library's way: lucena plays with `play_unchecked` and reads the hash the new position keeps; shakmaty plays the move on a copy and updates the hash from the move with `update_zobrist_hash`, hashing the new position from scratch when the update gives none. Checked equal before timing.
fn play_and_zobrist(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("play_and_zobrist/six-positions");
    let lucena: Vec<(Position, Vec<lucena::Move>)> = POSITIONS
        .iter()
        .map(|fen| {
            let position = lucena_position(fen);
            let moves = position.legal_moves().iter().collect();
            (position, moves)
        })
        .collect();
    let shakmaty: Vec<(Chess, Zobrist64, Vec<shakmaty::Move>)> = POSITIONS
        .iter()
        .map(|fen| {
            let position = shakmaty_position(fen);
            let hash = position.zobrist_hash::<Zobrist64>(EnPassantMode::Legal);
            let moves = position.legal_moves().into_iter().collect();
            (position, hash, moves)
        })
        .collect();
    for ((position, moves), (reference, hash, _)) in lucena.iter().zip(&shakmaty) {
        for chess_move in moves {
            let uci = Uci::from_move(*chess_move).to_string();
            let reference_move = UciMove::from_ascii(uci.as_bytes())
                .ok()
                .and_then(|read| read.to_move(reference).ok())
                .unwrap_or_else(|| panic!("shakmaty refuses {uci}"));
            let mut next = reference.clone();
            next.play_unchecked(reference_move);
            assert_eq!(
                position.play_unchecked(*chess_move).zobrist().value(),
                shakmaty_zobrist_after(reference, *hash, reference_move, &next).0,
                "{uci} at {}",
                position.fen()
            );
        }
    }
    group.bench_function("lucena", |bencher| {
        bencher.iter(|| {
            for (position, moves) in black_box(&lucena) {
                for chess_move in moves {
                    let next = position.play_unchecked(*chess_move);
                    black_box((next, next.zobrist()));
                }
            }
        });
    });
    group.bench_function("shakmaty", |bencher| {
        bencher.iter(|| {
            for (position, hash, moves) in black_box(&shakmaty) {
                for chess_move in moves {
                    let mut next = position.clone();
                    next.play_unchecked(*chess_move);
                    let updated = shakmaty_zobrist_after(position, *hash, *chess_move, &next);
                    black_box((next, updated));
                }
            }
        });
    });
    group.finish();
}

/// The corpus of the conformance tests: 14,280 games of FIDE events (`lucena-conformance/tests/fixtures/README.md`).
const CORPUS: &[u8] = include_bytes!("../tests/fixtures/sample.pgn");

/// The number of games of the corpus, as lucena reads it.
const CORPUS_GAMES: usize = 14_280;

/// The games of the corpus pgn-reader reads as two, by their index in lucena's reading: a comment, a blank line, then the result, and no move (`lucena-conformance/tests/pgn.rs`).
const SPLIT_BY_PGN_READER: [usize; 2] = [11_656, 11_661];

fn length(bytes: &[u8]) -> u64 {
    u64::try_from(bytes.len()).unwrap_or(u64::MAX)
}

/// What a reading gave its visitor, counted.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
struct Counts {
    games: usize,
    tags: u64,
    tag_bytes: u64,
    moves: u64,
    nags: u64,
    comments: u64,
    variations: u64,
    results: u64,
}

/// lucena's visitor touching every event of every game, and counting it.
#[derive(Default)]
struct LucenaCounting {
    counts: Counts,
    faults: u64,
}

impl<'input> edwards::Visitor<'input> for LucenaCounting {
    type Output = ();

    fn tag(&mut self, name: &'input [u8], value: &'input [u8]) -> edwards::Control {
        self.counts.tags += 1;
        self.counts.tag_bytes += length(name) + length(value);
        edwards::Control::Continue
    }

    fn comment(&mut self, _comment: &'input [u8]) -> edwards::Control {
        self.counts.comments += 1;
        edwards::Control::Continue
    }

    fn san(&mut self, san: San, _token: &'input [u8]) -> edwards::Control {
        black_box(san);
        self.counts.moves += 1;
        edwards::Control::Continue
    }

    fn nag(&mut self, nag: edwards::Nag) -> edwards::Control {
        black_box(nag);
        self.counts.nags += 1;
        edwards::Control::Continue
    }

    fn begin_variation(&mut self) -> edwards::Control {
        self.counts.variations += 1;
        edwards::Control::Continue
    }

    fn result(&mut self, result: edwards::GameResult) -> edwards::Control {
        black_box(result);
        self.counts.results += 1;
        edwards::Control::Continue
    }

    fn error(&mut self, error: edwards::PgnError) -> edwards::Control {
        black_box(error);
        self.faults += 1;
        edwards::Control::Continue
    }

    fn end_game(&mut self) {
        self.counts.games += 1;
    }
}

/// pgn-reader's visitor touching every event of every game, and counting it.
#[derive(Default)]
struct ReferenceCounting {
    counts: Counts,
}

impl pgn_reader::Visitor for ReferenceCounting {
    type Tags = ();
    type Movetext = ();
    type Output = ();

    fn begin_tags(&mut self) -> ControlFlow<(), ()> {
        ControlFlow::Continue(())
    }

    fn tag(&mut self, _tags: &mut (), name: &[u8], value: RawTag<'_>) -> ControlFlow<()> {
        self.counts.tags += 1;
        self.counts.tag_bytes += length(name) + length(value.as_bytes());
        ControlFlow::Continue(())
    }

    fn begin_movetext(&mut self, _tags: ()) -> ControlFlow<(), ()> {
        ControlFlow::Continue(())
    }

    fn san(&mut self, _movetext: &mut (), san_plus: SanPlus) -> ControlFlow<()> {
        black_box(san_plus);
        self.counts.moves += 1;
        ControlFlow::Continue(())
    }

    fn nag(&mut self, _movetext: &mut (), nag: pgn_reader::Nag) -> ControlFlow<()> {
        black_box(nag);
        self.counts.nags += 1;
        ControlFlow::Continue(())
    }

    fn comment(&mut self, _movetext: &mut (), _comment: RawComment<'_>) -> ControlFlow<()> {
        self.counts.comments += 1;
        ControlFlow::Continue(())
    }

    fn begin_variation(&mut self, _movetext: &mut ()) -> ControlFlow<(), Skip> {
        self.counts.variations += 1;
        ControlFlow::Continue(Skip(false))
    }

    fn outcome(&mut self, _movetext: &mut (), outcome: Outcome) -> ControlFlow<()> {
        black_box(outcome);
        self.counts.results += 1;
        ControlFlow::Continue(())
    }

    fn end_game(&mut self, _movetext: ()) {
        self.counts.games += 1;
    }
}

/// Every event of `input` read by lucena, counted, with the faults it reports.
fn lucena_tokenize(input: &[u8]) -> (Counts, u64) {
    let mut reader = edwards::Reader::new(input);
    let mut visitor = LucenaCounting::default();
    while reader.read_game(&mut visitor).is_some() {}
    (visitor.counts, visitor.faults)
}

/// Every event of `input` read by pgn-reader, counted.
fn reference_tokenize(input: &[u8]) -> Counts {
    let mut reader = pgn_reader::Reader::new(input);
    let mut visitor = ReferenceCounting::default();
    while reader
        .read_game(&mut visitor)
        .unwrap_or_else(|error| panic!("pgn-reader stops: {error}"))
        .is_some()
    {}
    visitor.counts
}

/// The corpus read with a visitor touching every event, by lucena and by pgn-reader; their counts checked equal before timing, but for the two games pgn-reader splits.
fn pgn_tokenizing(criterion: &mut Criterion) {
    let (lucena, faults) = lucena_tokenize(CORPUS);
    let reference = reference_tokenize(CORPUS);
    assert_eq!(faults, 0, "lucena's faults in the corpus");
    assert_eq!(lucena.games, CORPUS_GAMES, "lucena's games");
    assert_eq!(
        reference,
        Counts {
            games: CORPUS_GAMES + SPLIT_BY_PGN_READER.len(),
            ..lucena
        },
        "pgn-reader's counts against lucena's"
    );
    let mut group = criterion.benchmark_group("pgn_tokenizing/corpus");
    group.sample_size(20);
    group.throughput(Throughput::Bytes(length(CORPUS)));
    group.bench_function("lucena", |bencher| {
        bencher.iter(|| lucena_tokenize(black_box(CORPUS)));
    });
    group.bench_function("pgn-reader", |bencher| {
        bencher.iter(|| reference_tokenize(black_box(CORPUS)));
    });
    group.finish();
}

/// lucena's visitor touching every tag and skipping every movetext, counting the games and the tags.
#[derive(Default)]
struct LucenaSkipping {
    counts: Counts,
}

impl<'input> edwards::Visitor<'input> for LucenaSkipping {
    type Output = ();

    fn tag(&mut self, name: &'input [u8], value: &'input [u8]) -> edwards::Control {
        self.counts.tags += 1;
        self.counts.tag_bytes += length(name) + length(value);
        edwards::Control::Continue
    }

    fn begin_movetext(&mut self) -> edwards::Control {
        edwards::Control::Skip
    }

    fn end_game(&mut self) {
        self.counts.games += 1;
    }
}

/// pgn-reader's visitor touching every tag and skipping every movetext, counting the games and the tags.
#[derive(Default)]
struct ReferenceSkipping {
    counts: Counts,
}

impl pgn_reader::Visitor for ReferenceSkipping {
    type Tags = ();
    type Movetext = ();
    type Output = ();

    fn begin_tags(&mut self) -> ControlFlow<(), ()> {
        self.counts.games += 1;
        ControlFlow::Continue(())
    }

    fn tag(&mut self, _tags: &mut (), name: &[u8], value: RawTag<'_>) -> ControlFlow<()> {
        self.counts.tags += 1;
        self.counts.tag_bytes += length(name) + length(value.as_bytes());
        ControlFlow::Continue(())
    }

    fn begin_movetext(&mut self, _tags: ()) -> ControlFlow<(), ()> {
        ControlFlow::Break(())
    }

    fn end_game(&mut self, _movetext: ()) {}
}

/// The games and the tags of `input` read by lucena, counted, the movetexts skipped.
fn lucena_skip(input: &[u8]) -> Counts {
    let mut reader = edwards::Reader::new(input);
    let mut visitor = LucenaSkipping::default();
    while reader.read_game(&mut visitor).is_some() {}
    visitor.counts
}

/// The games and the tags of `input` read by pgn-reader, counted, the movetexts skipped.
fn reference_skip(input: &[u8]) -> Counts {
    let mut reader = pgn_reader::Reader::new(input);
    let mut visitor = ReferenceSkipping::default();
    while reader
        .read_game(&mut visitor)
        .unwrap_or_else(|error| panic!("pgn-reader stops: {error}"))
        .is_some()
    {}
    visitor.counts
}

/// The tags of the corpus read and its movetexts skipped, by lucena and by pgn-reader; their counts checked equal before timing, but for the two games pgn-reader splits.
fn pgn_skipping(criterion: &mut Criterion) {
    let lucena = lucena_skip(CORPUS);
    assert_eq!(lucena.games, CORPUS_GAMES, "lucena's games");
    assert_eq!(
        reference_skip(CORPUS),
        Counts {
            games: CORPUS_GAMES + SPLIT_BY_PGN_READER.len(),
            ..lucena
        },
        "pgn-reader's counts against lucena's"
    );
    let mut group = criterion.benchmark_group("pgn_skipping/corpus");
    group.sample_size(20);
    group.throughput(Throughput::Bytes(length(CORPUS)));
    group.bench_function("lucena", |bencher| {
        bencher.iter(|| lucena_skip(black_box(CORPUS)));
    });
    group.bench_function("pgn-reader", |bencher| {
        bencher.iter(|| reference_skip(black_box(CORPUS)));
    });
    group.finish();
}

/// lucena's replay handler, counting the moves played and giving each game's final position.
#[derive(Default)]
struct LucenaPlaying {
    moves: u64,
}

impl edwards::ReplayHandler<'_> for LucenaPlaying {
    type Output = Position;

    fn chess_move(&mut self, _position: &Position, chess_move: lucena::Move, _san: San) -> edwards::Control {
        black_box(chess_move);
        self.moves += 1;
        edwards::Control::Continue
    }

    fn end_game(&mut self, position: &Position, _result: Option<edwards::GameResult>) -> Position {
        *position
    }
}

/// A game being replayed by shakmaty: its position, and whether a move it refuses ended the main line.
struct ReferenceGame {
    position: Chess,
    broken: bool,
}

/// pgn-reader's visitor playing each game's main line with shakmaty, from the game's `FEN` tag when it has one, variations skipped; it counts the moves played and gives each game's final position.
#[derive(Default)]
struct ReferencePlaying {
    moves: u64,
}

impl pgn_reader::Visitor for ReferencePlaying {
    type Tags = Chess;
    type Movetext = ReferenceGame;
    type Output = Chess;

    fn begin_tags(&mut self) -> ControlFlow<Chess, Chess> {
        ControlFlow::Continue(Chess::default())
    }

    fn tag(&mut self, position: &mut Chess, name: &[u8], value: RawTag<'_>) -> ControlFlow<Chess> {
        if name == b"FEN" {
            *position = Fen::from_ascii(value.as_bytes())
                .ok()
                .and_then(|fen| fen.into_position(CastlingMode::Standard).ok())
                .unwrap_or_else(|| panic!("shakmaty refuses the FEN {}", value.as_bytes().escape_ascii()));
        }
        ControlFlow::Continue(())
    }

    fn begin_movetext(&mut self, position: Chess) -> ControlFlow<Chess, ReferenceGame> {
        ControlFlow::Continue(ReferenceGame {
            position,
            broken: false,
        })
    }

    fn san(&mut self, game: &mut ReferenceGame, san_plus: SanPlus) -> ControlFlow<Chess> {
        if !game.broken {
            match san_plus.san.to_move(&game.position) {
                Ok(chess_move) => {
                    game.position.play_unchecked(chess_move);
                    self.moves += 1;
                }
                Err(_) => game.broken = true,
            }
        }
        ControlFlow::Continue(())
    }

    fn begin_variation(&mut self, _game: &mut ReferenceGame) -> ControlFlow<Chess, Skip> {
        ControlFlow::Continue(Skip(true))
    }

    fn end_game(&mut self, game: ReferenceGame) -> Chess {
        game.position
    }
}

/// lucena's replay of `input`: each game's final position given to `each`, and the moves played.
fn lucena_replay(input: &[u8], mut each: impl FnMut(&Position)) -> u64 {
    let mut reader = edwards::Reader::new(input);
    let mut replay = edwards::Replay::new(LucenaPlaying::default());
    while let Some(position) = reader.read_game(&mut replay) {
        each(&position);
    }
    replay.handler().moves
}

/// pgn-reader's and shakmaty's replay of `input`: each game's final position given to `each`, and the moves played.
fn reference_replay(input: &[u8], mut each: impl FnMut(&Chess)) -> u64 {
    let mut reader = pgn_reader::Reader::new(input);
    let mut visitor = ReferencePlaying::default();
    while let Some(position) = reader
        .read_game(&mut visitor)
        .unwrap_or_else(|error| panic!("pgn-reader stops: {error}"))
    {
        each(&position);
    }
    visitor.moves
}

/// Every game's main line of the corpus played, by lucena's `Replay` and by pgn-reader with shakmaty; before timing, the moves played are checked equal and every game's final position through its Zobrist hash, each game pgn-reader splits made one again.
fn pgn_replaying(criterion: &mut Criterion) {
    let mut lucena = Vec::new();
    let lucena_moves = lucena_replay(CORPUS, |position| lucena.push(position.zobrist().value()));
    let mut reference = Vec::new();
    let reference_moves = reference_replay(CORPUS, |position| {
        reference.push(position.zobrist_hash::<Zobrist64>(EnPassantMode::Legal).0);
    });
    let starting = Position::starting().zobrist().value();
    for (shift, index) in SPLIT_BY_PGN_READER.iter().enumerate().rev() {
        let second_part = index + shift + 1;
        assert_eq!(
            reference.get(second_part),
            Some(&starting),
            "the second part of the game {index} pgn-reader splits"
        );
        reference.remove(second_part);
    }
    assert_eq!(lucena.len(), CORPUS_GAMES, "lucena's games");
    assert!(lucena == reference, "final positions differ");
    assert_eq!(lucena_moves, reference_moves, "moves played");
    let mut group = criterion.benchmark_group("pgn_replaying/corpus");
    group.sample_size(10);
    group.throughput(Throughput::Bytes(length(CORPUS)));
    group.bench_function("lucena", |bencher| {
        bencher.iter(|| {
            lucena_replay(black_box(CORPUS), |position| {
                black_box(position);
            })
        });
    });
    group.bench_function("pgn-reader", |bencher| {
        bencher.iter(|| {
            reference_replay(black_box(CORPUS), |position| {
                black_box(position);
            })
        });
    });
    group.finish();
}

criterion_group!(
    benches,
    perfts,
    legal_moves,
    play_checked,
    distinct_positions,
    san_from_move,
    san_to_move,
    uci_to_move,
    zobrist,
    play_and_zobrist,
    pgn_tokenizing,
    pgn_skipping,
    pgn_replaying
);
criterion_main!(benches);
