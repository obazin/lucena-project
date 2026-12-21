# Performance

## What is measured

The hot paths of `.claude/rules/performance.md`: legal move generation, `play`, legality checks, Zobrist hashing, SAN and UCI conversion, and PGN reading. Each is measured with criterion benchmarks: those of each crate's `benches` directory for judith alone, and a comparison bench in `crates/judith-conformance/` running the same work on judith, shakmaty and chess on the same machine.

## How

`just bench` runs every benchmark in release mode with fat LTO. A figure is recorded with the machine, the commit and the toolchain; a comparison is only made between figures of one machine.

## Figures

Criterion medians from `just bench` on an AMD Ryzen 7 7840HS, commit 1266366, rustc 1.99.0, the bench profile (fat LTO, one codegen unit), criterion 0.8.2, shakmaty 0.30.3 and chess 3.2.0. Each perft counts the last level in bulk, with each library's public API; the legal moves are generated and every move walked; in checked play each legal move is played by the call that checks it first, judith's `play` (`crates/judith-conformance/benches/comparison.rs`).

| Work | judith | shakmaty | chess |
|---|---|---|---|
| Perft, starting position, depth 5 (4,865,609 leaves) | 10.27 ms | 12.81 ms | 13.64 ms |
| Perft, Chess Programming Wiki position 2, depth 4 (4,085,603 leaves) | 7.68 ms | 11.35 ms | 8.43 ms |
| Legal moves of the wiki's six positions, every move walked | 482 ns | 517 ns | 484 ns |
| Every legal move of the wiki's six positions, played checked | 3.79 µs | 4.87 µs | 13.76 µs |

judith takes 0.80 times shakmaty's time on the starting position's perft, 0.68 times on position 2's, 0.93 times on the legal moves, and 0.78 times on checked play, where `play` generates only the moves of the piece played. The ratios move by a few hundredths from one build to the next, as the code's layout changes.

judith alone (`crates/judith/benches/moves.rs`), same machine and build:

| Position | `legal_moves`, no move built | every legal move built and played with `play_unchecked` | every legal move played with `play` |
|---|---|---|---|
| Initial | 34.9 ns | 223 ns | 505 ns |
| Position 2 (Kiwipete) | 58.0 ns | 562 ns | 1.28 µs |
| Position 3 | 38.8 ns | 166 ns | 370 ns |
| Position 4 | 38.7 ns | 78.0 ns | 159 ns |
| Position 5 | 53.9 ns | 520 ns | 1.16 µs |
| Position 6 | 42.9 ns | 542 ns | 1.14 µs |

Perft alone: 9.98 ms for the starting position at depth 5, 7.42 ms for position 2 at depth 4.

### Notation

Criterion medians from `just bench` on an AMD Ryzen 7 7840HS, commit ff1eb19, rustc 1.99.0, the same bench profile and library versions. Every legal move of the wiki's six positions is written as SAN with its suffix into one buffer cleared before each move; the SAN and the UCI of every legal move, prepared before timing, are read and converted to the legal move. judith uses `San::from_move`, `San::parse` and `to_move`, `Uci::parse` and `to_move`; shakmaty `SanPlus::from_move`, `SanPlus::from_ascii` and `San::to_move`, `UciMove::from_ascii` and `to_move`; chess `ChessMove::from_san`, and `ChessMove::from_str` then `Board::legal` (`crates/judith-conformance/benches/comparison.rs`).

| Work | judith | shakmaty | chess |
|---|---|---|---|
| Every legal move of the six positions written as SAN | 5.91 µs | 8.07 µs | no SAN writer |
| The SAN of every legal move converted to the move | 3.36 µs | 5.04 µs | 27.90 µs |
| The UCI of every legal move converted to the move | 3.78 µs | 3.87 µs | 17.73 µs |

judith takes 0.73 times shakmaty's time to write SAN, 0.67 times to convert SAN, and 0.98 times to convert UCI. chess refuses the four promotions with capture `dxc8=Q`, `dxc8=R`, `dxc8=B` and `dxc8=N` of position 5, and returns an error for them inside its timing.

judith alone (`crates/judith/benches/notation.rs`), same machine and build:

| Position | every legal move written as SAN | its SAN converted to the move | its UCI converted to the move |
|---|---|---|---|
| Initial | 526 ns | 556 ns | 308 ns |
| Position 2 (Kiwipete) | 1.57 µs | 1.16 µs | 779 ns |
| Position 3 | 469 ns | 314 ns | 222 ns |
| Position 4 | 198 ns | 137 ns | 91.5 ns |
| Position 5 | 1.39 µs | 1.05 µs | 719 ns |
| Position 6 | 1.55 µs | 996 ns | 671 ns |

`just perft`, every published count of `crates/judith-conformance/tests/fixtures/` (about 17 billion leaves, counted in bulk, one thread per position): 14.9 s of tests on an AMD Ryzen 7 7840HS, commit 1266366, rustc 1.99.0.
