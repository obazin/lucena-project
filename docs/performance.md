# Performance

## What is measured

The hot paths of `.claude/rules/performance.md`: legal move generation, `play`, legality checks, Zobrist hashing, SAN and UCI conversion, and PGN reading. Each is measured with criterion benchmarks: those of each crate's `benches` directory for judith alone, and a comparison bench in `crates/judith-conformance/` running the same work on judith, shakmaty and chess on the same machine.

## How

`just bench` runs every benchmark in release mode with fat LTO. A figure is recorded with the machine, the commit and the toolchain; a comparison is only made between figures of one machine.

## Figures

Criterion medians from `just bench` on an AMD Ryzen 7 7840HS, commit 5b6265e, rustc 1.99.0, the bench profile (fat LTO, one codegen unit), criterion 0.8.2, shakmaty 0.30.3 and chess 3.2.0. Each perft counts the last level in bulk, with each library's public API; the legal moves are generated and every move walked (`crates/judith-conformance/benches/comparison.rs`).

| Work | judith | shakmaty | chess |
|---|---|---|---|
| Perft, starting position, depth 5 (4,865,609 leaves) | 11.16 ms | 12.26 ms | 13.76 ms |
| Perft, Chess Programming Wiki position 2, depth 4 (4,085,603 leaves) | 7.94 ms | 11.07 ms | 8.65 ms |
| Legal moves of the wiki's six positions, every move walked | 468 ns | 512 ns | 488 ns |

judith takes 0.91 times shakmaty's time on the starting position's perft, 0.72 times on position 2's, and 0.91 times on the legal moves: the speed gate of `.claude/rules/performance.md` is met. The ratios move by a few hundredths from one build to the next, as the code's layout changes.

judith alone (`crates/judith/benches/moves.rs`), same machine and build:

| Position | `legal_moves`, no move built | every legal move built and played with `play_unchecked` |
|---|---|---|
| Initial | 32.2 ns | 342 ns |
| Position 2 (Kiwipete) | 54.6 ns | 849 ns |
| Position 3 | 36.7 ns | 261 ns |
| Position 4 | 37.2 ns | 121 ns |
| Position 5 | 50.5 ns | 826 ns |
| Position 6 | 39.3 ns | 874 ns |

Perft alone: 11.74 ms for the starting position at depth 5, 8.16 ms for position 2 at depth 4.

`just perft`, every published count of `crates/judith-conformance/tests/fixtures/` (about 17 billion leaves, counted in bulk, one thread per position): 17.9 s of tests on an AMD Ryzen 7 7840HS, commit 5b6265e, rustc 1.99.0.
