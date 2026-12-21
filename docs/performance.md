# Performance

## What is measured

The hot paths of `.claude/rules/performance.md`: legal move generation, `play`, legality checks, Zobrist hashing, SAN and UCI conversion, and PGN reading. Each is measured with criterion benchmarks: those of each crate's `benches` directory for judith alone, and a comparison bench in `crates/judith-conformance/` running the same work on judith, shakmaty and chess on the same machine.

## How

`just bench` runs every benchmark in release mode with fat LTO. A figure is recorded with the machine, the commit and the toolchain; a comparison is only made between figures of one machine.

## Figures

Criterion medians from `just bench` on an AMD Ryzen 7 7840HS, commit 786368d, rustc 1.99.0, the bench profile (fat LTO, one codegen unit), criterion 0.8.2, shakmaty 0.30.3 and chess 3.2.0. Each perft counts the last level in bulk, with each library's public API; the legal moves are generated and every move walked; in checked play each legal move is played by the call that checks it first, judith's `play` (`crates/judith-conformance/benches/comparison.rs`).

| Work | judith | shakmaty | chess |
|---|---|---|---|
| Perft, starting position, depth 5 (4,865,609 leaves) | 10.38 ms | 12.77 ms | 13.66 ms |
| Perft, Chess Programming Wiki position 2, depth 4 (4,085,603 leaves) | 7.86 ms | 11.37 ms | 8.45 ms |
| Legal moves of the wiki's six positions, every move walked | 480 ns | 521 ns | 487 ns |
| Every legal move of the wiki's six positions, played checked | 3.90 µs | 4.92 µs | 13.73 µs |

judith takes 0.81 times shakmaty's time on the starting position's perft, 0.69 times on position 2's, 0.92 times on the legal moves, and 0.79 times on checked play, where `play` generates only the moves of the piece played. The ratios move by a few hundredths from one build to the next, as the code's layout changes.

judith alone (`crates/judith/benches/moves.rs`), same machine and build:

| Position | `legal_moves`, no move built | every legal move built and played with `play_unchecked` | every legal move played with `play` |
|---|---|---|---|
| Initial | 35.1 ns | 229 ns | 508 ns |
| Position 2 (Kiwipete) | 57.1 ns | 576 ns | 1.27 µs |
| Position 3 | 39.0 ns | 171 ns | 376 ns |
| Position 4 | 39.2 ns | 80.4 ns | 160 ns |
| Position 5 | 55.0 ns | 530 ns | 1.17 µs |
| Position 6 | 42.8 ns | 557 ns | 1.15 µs |

Perft alone: 10.14 ms for the starting position at depth 5, 7.51 ms for position 2 at depth 4.

`just perft`, every published count of `crates/judith-conformance/tests/fixtures/` (about 17 billion leaves, counted in bulk, one thread per position): 15.2 s of tests on an AMD Ryzen 7 7840HS, commit 786368d, rustc 1.99.0.
