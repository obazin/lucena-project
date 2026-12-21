//! Benchmarks of judith's notation (`docs/performance.md`): every legal move of the Chess Programming Wiki's six perft positions written as SAN with its suffix, and the SAN and the UCI of every legal move read and converted back to the move.
//!
//! `just bench` runs them with the bench profile; the comparison with shakmaty and chess lives in `crates/judith-conformance/benches/comparison.rs`.

#![expect(
    clippy::panic,
    reason = "a bench given a position judith refuses, or a notation it converts wrongly, stops before timing, as a test fails"
)]

use std::fmt::Write as _;
use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use judith::{Move, Position, San, Uci};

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

/// A position and each of its legal moves with its SAN and its UCI, prepared before timing, and checked to convert back to the move.
fn prepared(fen: &str) -> (Position, Vec<(Move, String, String)>) {
    let position = Position::from_fen(fen).unwrap_or_else(|error| panic!("{fen}: {error}"));
    let moves = position
        .legal_moves()
        .iter()
        .map(|chess_move| {
            let san = San::from_move(&position, chess_move).to_string();
            let uci = Uci::from_move(chess_move).to_string();
            let read_san = San::parse(&san).ok().and_then(|read| read.to_move(&position).ok());
            let read_uci = Uci::parse(&uci).ok().and_then(|read| read.to_move(&position).ok());
            assert!(
                read_san == Some(chess_move) && read_uci == Some(chess_move),
                "{san} or {uci} does not convert back at {fen}"
            );
            (chess_move, san, uci)
        })
        .collect();
    (position, moves)
}

/// Every legal move written as SAN with its suffix, into one buffer cleared before each move.
fn san_from_move(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("san_from_move");
    for (name, fen) in POSITIONS {
        let (position, moves) = prepared(fen);
        let mut text = String::with_capacity(16);
        group.bench_function(name, |bencher| {
            bencher.iter(|| {
                for (chess_move, _, _) in &moves {
                    text.clear();
                    write!(text, "{}", San::from_move(black_box(&position), *chess_move)).ok();
                    black_box(&text);
                }
            });
        });
    }
    group.finish();
}

/// The SAN of every legal move read to the letter of the standard and converted to the move.
fn san_to_move(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("san_to_move");
    for (name, fen) in POSITIONS {
        let (position, moves) = prepared(fen);
        group.bench_function(name, |bencher| {
            bencher.iter(|| {
                for (_, san, _) in &moves {
                    let read = San::parse(black_box(san)).ok();
                    black_box(read.and_then(|read| read.to_move(&position).ok()));
                }
            });
        });
    }
    group.finish();
}

/// The UCI of every legal move read and converted to the move.
fn uci_to_move(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("uci_to_move");
    for (name, fen) in POSITIONS {
        let (position, moves) = prepared(fen);
        group.bench_function(name, |bencher| {
            bencher.iter(|| {
                for (_, _, uci) in &moves {
                    let read = Uci::parse(black_box(uci)).ok();
                    black_box(read.and_then(|read| read.to_move(&position).ok()));
                }
            });
        });
    }
    group.finish();
}

criterion_group!(benches, san_from_move, san_to_move, uci_to_move);
criterion_main!(benches);
