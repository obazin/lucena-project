//! Benchmarks of lucena's hot paths in move generation (`docs/performance.md`): the legal moves, `play_unchecked` and the checked `play` on the Chess Programming Wiki's six perft positions, and perft.
//!
//! `just bench` runs them with the bench profile; the comparison with shakmaty and chess lives in `crates/lucena-conformance/benches/comparison.rs`.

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

/// The number of move sequences of `depth` moves, the last level counted in bulk.
fn perft(position: &Position, depth: u32) -> u64 {
    let moves = position.legal_moves();
    match depth {
        0 => 1,
        1 => u64::try_from(moves.len()).unwrap_or(u64::MAX),
        _ => moves
            .iter()
            .map(|chess_move| perft(&position.play_unchecked(chess_move), depth - 1))
            .sum(),
    }
}

fn legal_moves(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("legal_moves");
    for (name, fen) in POSITIONS {
        let position = position(fen);
        group.bench_function(name, |bencher| {
            bencher.iter(|| black_box(black_box(&position).legal_moves()));
        });
    }
    group.finish();
}

fn play(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("play");
    for (name, fen) in POSITIONS {
        let position = position(fen);
        let moves = position.legal_moves();
        group.bench_function(name, |bencher| {
            bencher.iter(|| {
                for chess_move in &moves {
                    black_box(black_box(&position).play_unchecked(chess_move));
                }
            });
        });
    }
    group.finish();
}

/// `play`, which checks each move before playing it, of every legal move.
fn play_checked(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("play_checked");
    for (name, fen) in POSITIONS {
        let position = position(fen);
        let moves = position.legal_moves();
        group.bench_function(name, |bencher| {
            bencher.iter(|| {
                for chess_move in &moves {
                    black_box(black_box(&position).play(chess_move)).ok();
                }
            });
        });
    }
    group.finish();
}

fn perfts(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("perft");
    group.sample_size(10);
    // The published counts (Chess Programming Wiki, "Perft Results"), checked before timing.
    for (name, fen, depth, expected) in [
        ("initial-5", POSITIONS[0].1, 5, 4_865_609),
        ("kiwipete-4", POSITIONS[1].1, 4, 4_085_603),
    ] {
        let position = position(fen);
        assert_eq!(perft(&position, depth), expected, "{name}");
        group.bench_function(name, |bencher| bencher.iter(|| perft(black_box(&position), depth)));
    }
    group.finish();
}

criterion_group!(benches, legal_moves, play, play_checked, perfts);
criterion_main!(benches);
