//! The same work on judith, shakmaty and chess, on the same machine (`docs/performance.md`): perft of the starting position at depth 5 and of the Chess Programming Wiki's position 2 at depth 4, the legal moves of the wiki's six positions, and their moves played after a legality check.
//!
//! Each library is used through its own public API, each perft counting the last level in bulk by the length of the legal move list. shakmaty is GPL-licensed and used here only (`.claude/rules/clean-room.md`).

#![expect(
    clippy::panic,
    reason = "a bench given a position a library refuses stops before timing, as a test fails"
)]

use std::hint::black_box;
use std::str::FromStr;

use chess::{Board, MoveGen};
use criterion::{Criterion, criterion_group, criterion_main};
use judith::Position;
use shakmaty::fen::Fen;
use shakmaty::{CastlingMode, Chess, Position as _};

/// The Chess Programming Wiki's six perft positions.
const POSITIONS: [&str; 6] = [
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
    "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
    "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
    "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
    "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
    "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
];

/// The perfts compared, with their published counts (Chess Programming Wiki, "Perft Results"), checked before timing.
const PERFTS: [(&str, &str, u32, u64); 2] = [
    ("start-5", POSITIONS[0], 5, 4_865_609),
    ("kiwipete-4", POSITIONS[1], 4, 4_085_603),
];

fn judith_position(fen: &str) -> Position {
    Position::from_fen(fen).unwrap_or_else(|error| panic!("judith refuses {fen}: {error}"))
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

fn count(length: usize) -> u64 {
    u64::try_from(length).unwrap_or(u64::MAX)
}

fn judith_perft(position: &Position, depth: u32) -> u64 {
    let moves = position.legal_moves();
    if depth <= 1 {
        return count(moves.len());
    }
    moves
        .iter()
        .map(|chess_move| judith_perft(&position.play_unchecked(chess_move), depth - 1))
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

fn perfts(criterion: &mut Criterion) {
    for (name, fen, depth, expected) in PERFTS {
        let mut group = criterion.benchmark_group(format!("perft/{name}"));
        group.sample_size(10);
        let judith = judith_position(fen);
        let shakmaty = shakmaty_position(fen);
        let chess = chess_board(fen);
        assert_eq!(judith_perft(&judith, depth), expected, "judith, {name}");
        assert_eq!(shakmaty_perft(&shakmaty, depth), expected, "shakmaty, {name}");
        assert_eq!(chess_perft(&chess, depth), expected, "chess, {name}");
        group.bench_function("judith", |bencher| {
            bencher.iter(|| judith_perft(black_box(&judith), depth));
        });
        group.bench_function("shakmaty", |bencher| {
            bencher.iter(|| shakmaty_perft(black_box(&shakmaty), depth));
        });
        group.bench_function("chess", |bencher| {
            bencher.iter(|| chess_perft(black_box(&chess), depth));
        });
        group.finish();
    }
}

/// Every legal move of the six positions, produced in full: judith's and shakmaty's lists, and every move of chess's generator.
fn legal_moves(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("legal_moves/six-positions");
    let judith: Vec<Position> = POSITIONS.iter().map(|fen| judith_position(fen)).collect();
    let shakmaty: Vec<Chess> = POSITIONS.iter().map(|fen| shakmaty_position(fen)).collect();
    let chess: Vec<Board> = POSITIONS.iter().map(|fen| chess_board(fen)).collect();
    group.bench_function("judith", |bencher| {
        bencher.iter(|| {
            for position in black_box(&judith) {
                for chess_move in &position.legal_moves() {
                    black_box(chess_move);
                }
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
    group.finish();
}

/// Every legal move of the six positions played after a legality check, as a move from outside (typed, read from a file) is played.
fn play_checked(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("play_checked/six-positions");
    let judith: Vec<(Position, Vec<judith::Move>)> = POSITIONS
        .iter()
        .map(|fen| {
            let position = judith_position(fen);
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
    group.bench_function("judith", |bencher| {
        bencher.iter(|| {
            for (position, moves) in black_box(&judith) {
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
    group.finish();
}

criterion_group!(benches, perfts, legal_moves, play_checked);
criterion_main!(benches);
