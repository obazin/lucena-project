# Performance

## What is measured

The hot paths of `.claude/rules/performance.md`: legal move generation, `play`, legality checks, Zobrist hashing, SAN and UCI conversion, and PGN reading. Each is measured with criterion benchmarks: those of each crate's `benches` directory for judith alone, and a comparison bench in `crates/judith-conformance/` running the same work on judith, shakmaty and chess on the same machine.

## How

`just bench` runs every benchmark in release mode with fat LTO. A figure is recorded with the machine, the commit and the toolchain; a comparison is only made between figures of one machine.

## Figures

Criterion medians from `just bench` on an AMD Ryzen 7 7840HS, commit 65570af, rustc 1.99.0, the bench profile (fat LTO, one codegen unit), criterion 0.8.2, shakmaty 0.30.3 and chess 3.2.0. Each perft counts the last level in bulk, with each library's public API; the legal moves are generated and every move walked; in checked play each legal move is played by the call that checks it first, judith's `play` (`crates/judith-conformance/benches/comparison.rs`).

| Work | judith | shakmaty | chess |
|---|---|---|---|
| Perft, starting position, depth 5 (4,865,609 leaves) | 10.86 ms | 12.98 ms | 13.79 ms |
| Perft, Chess Programming Wiki position 2, depth 4 (4,085,603 leaves) | 8.11 ms | 11.46 ms | 8.60 ms |
| Legal moves of the wiki's six positions, every move walked | 483 ns | 524 ns | 488 ns |
| Every legal move of the wiki's six positions, played checked | 4.40 µs | 5.07 µs | 13.99 µs |

judith takes 0.84 times shakmaty's time on the starting position's perft, 0.71 times on position 2's, 0.92 times on the legal moves, and 0.87 times on checked play, where `play` generates only the moves of the piece played. The ratios move by a few hundredths from one build to the next, as the code's layout changes.

judith alone (`crates/judith/benches/moves.rs`), same machine and build:

| Position | `legal_moves`, no move built | every legal move built and played with `play_unchecked` | every legal move played with `play` |
|---|---|---|---|
| Initial | 32.9 ns | 326 ns | 615 ns |
| Position 2 (Kiwipete) | 55.9 ns | 797 ns | 1.54 µs |
| Position 3 | 38.5 ns | 235 ns | 441 ns |
| Position 4 | 37.5 ns | 102 ns | 188 ns |
| Position 5 | 52.1 ns | 749 ns | 1.40 µs |
| Position 6 | 42.1 ns | 767 ns | 1.41 µs |

Perft alone: 10.81 ms for the starting position at depth 5, 8.05 ms for position 2 at depth 4.

`just perft`, every published count of `crates/judith-conformance/tests/fixtures/` (about 17 billion leaves, counted in bulk, one thread per position): 16.3 s of tests on an AMD Ryzen 7 7840HS, commit 65570af, rustc 1.99.0.
