//! Benchmarks of lucena's Zobrist hash (`docs/performance.md`) on the Chess Programming Wiki's six perft positions: the hash of a position, every legal move played and the new position's hash taken, and, for reference, a position built from its setup, its hash computed from scratch with the validation.
//!
//! `just bench` runs them with the bench profile; the comparison with shakmaty lives in `crates/lucena-conformance/benches/comparison.rs`.

#![expect(
    clippy::panic,
    reason = "a bench given a position lucena refuses stops before timing, as a test fails"
)]

use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use lucena::Position;

/// The Chess Programming Wiki's six perft positions, by name.
const POSITIONS: [(&str, &str); 6] = [
    ("initial", "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"),
    (
        "kiwipete",
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
    ),
    ("position-3", "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1"),
    (
        "position-4",
        "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
    ),
    (
        "position-5",
        "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
    ),
    (
        "position-6",
        "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
    ),
];

fn position(fen: &str) -> Position {
    Position::from_fen(fen).unwrap_or_else(|error| panic!("{fen}: {error}"))
}

/// The hash of each position: the hash the position keeps, and the en passant file when the capture is legal.
fn zobrist(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("zobrist");
    for (name, fen) in POSITIONS {
        let position = position(fen);
        group.bench_function(name, |bencher| {
            bencher.iter(|| black_box(black_box(&position).zobrist()));
        });
    }
    group.finish();
}

/// Every legal move played with `play_unchecked`, and the hash of the position it reaches taken; the position itself goes to `black_box` too, so that no part of the play is left out.
fn play_and_zobrist(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("play_and_zobrist");
    for (name, fen) in POSITIONS {
        let position = position(fen);
        let moves = position.legal_moves();
        group.bench_function(name, |bencher| {
            bencher.iter(|| {
                for chess_move in &moves {
                    let next = black_box(&position).play_unchecked(chess_move);
                    black_box((next, next.zobrist()));
                }
            });
        });
    }
    group.finish();
}

/// A position built from its setup: the validation, the checkers and the pins, and the hash computed from scratch, lucena's only way to a hash without a position already kept.
fn from_setup(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("from_setup");
    for (name, fen) in POSITIONS {
        let setup = position(fen).into_setup();
        group.bench_function(name, |bencher| {
            bencher.iter(|| black_box(Position::from_setup(black_box(setup))).ok());
        });
    }
    group.finish();
}

criterion_group!(benches, zobrist, play_and_zobrist, from_setup);
criterion_main!(benches);
