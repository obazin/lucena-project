# Performance

## What is measured

The hot paths of `.claude/rules/performance.md`: legal move generation, `play`, legality checks, Zobrist hashing, SAN and UCI conversion, and PGN reading. Each is measured with criterion benchmarks: those of each crate's `benches` directory for judith alone, and a comparison bench in `crates/judith-conformance/` running the same work on judith, shakmaty and chess on the same machine.

## How

`just bench` runs every benchmark in release mode with fat LTO. A figure is recorded with the machine, the commit and the toolchain; a comparison is only made between figures of one machine.

## Figures

Criterion medians from `just bench` on an AMD Ryzen 7 7840HS, commit 87d3d8e, rustc 1.99.0, the bench profile (fat LTO, one codegen unit), criterion 0.8.2, shakmaty 0.30.3 and chess 3.2.0. Each perft counts the last level in bulk, with each library's public API (`crates/judith-conformance/benches/comparison.rs`).

| Work | judith | shakmaty | chess |
|---|---|---|---|
| Perft, starting position, depth 5 (4,865,609 leaves) | 20.39 ms | 12.26 ms | 13.75 ms |
| Perft, Chess Programming Wiki position 2, depth 4 (4,085,603 leaves) | 14.04 ms | 11.09 ms | 8.56 ms |
| Legal moves of the wiki's six positions | 586 ns | 514 ns | 487 ns |

judith's perft is slower than shakmaty's: 1.66 times on the starting position, 1.27 times on position 2. The speed gate of `.claude/rules/performance.md` is not met.

judith alone (`crates/judith/benches/moves.rs`), same machine and build:

| Position | `legal_moves` | `play_unchecked` of every legal move |
|---|---|---|
| Initial | 85.0 ns | 416 ns |
| Position 2 (Kiwipete) | 124.4 ns | 1.028 µs |
| Position 3 | 72.6 ns | 321 ns |
| Position 4 | 77.5 ns | 126 ns |
| Position 5 | 113.4 ns | 966 ns |
| Position 6 | 103.9 ns | 1.061 µs |

Perft alone: 21.24 ms for the starting position at depth 5, 14.40 ms for position 2 at depth 4.

`just perft`, every published count of `crates/judith-conformance/tests/fixtures/` (about 17 billion leaves, counted in bulk, one thread per position): 31.5 s of tests, 44 s with the build, on an AMD Ryzen 7 7840HS, commit abc0fd8, rustc 1.99.0.
