# Performance

## What is measured

The hot paths of `.claude/rules/performance.md`: legal move generation, `play`, legality checks, Zobrist hashing, SAN and UCI conversion, and PGN reading. Each is measured with criterion benchmarks: those of each crate's `benches` directory for lucena alone, and a comparison bench in `lucena-conformance/` running the same work on lucena and other libraries on the same machine: shakmaty, chess and cozy-chess for perft, the legal moves and checked play; shakmaty and chess for SAN and UCI, cozy-chess having no SAN and writing castling in its moves as the king taking its rook; shakmaty alone for the hash, chess's being another and cozy-chess's not compared; and, on edwards, pgn-reader for PGN reading. The import of a PGN file by `luigi`, no hot path of the rule, is timed by one of its examples.

## How

`just bench` runs every benchmark in release mode with fat LTO. A figure is recorded with the machine, the commit and the toolchain; a comparison is only made between figures of one machine. Each library is built with the features `lucena-conformance/Cargo.toml` gives it and no `target-cpu` flag, since the speed must hold on every build and CPU; cozy-chess runs with its default features, so without PEXT.

`just bench-v3` runs the comparison bench with every library built for x86-64-v3 (AVX2, BMI2), in a target directory of its own. Its figures are information, not the measure.

Between two revisions, `just performance <revision>` counts the instructions each hot path runs (`lucena-conformance/examples/workloads.rs`), builds the earlier revision beside the working tree, and fails when one runs over 5 % more. CI does it on every change to `main`. It counts instructions, with valgrind on Linux and the processor's counter on macOS, because the time of one build on a shared machine moves by more than the slowdown looked for. An instruction count is no time: it does not see a cache miss or a mispredicted branch, so a figure of this page comes from `just bench`, and so does the proof of an optimisation.

## Figures

Criterion medians from `just bench` on an AMD Ryzen 7 7840HS, commit 9ce6e7c, rustc 1.101.0, the bench profile (fat LTO, one codegen unit), criterion 0.8.2, shakmaty 0.30.3, chess 3.2.0 and cozy-chess 0.3.4; the figures are the mean of two runs' medians, which agree within 2.3 %. Each perft counts the last level in bulk, with each library's public API; the legal moves are generated and every move walked, by a `for` loop for lucena and, on its own row, by the `for_each` of its iterator; in checked play each legal move is played after a legality check, by lucena's `play`, which checks the move it plays, and by cozy-chess's `is_legal` then `play_unchecked` on a copy of the board. The counts of every library are checked against the published ones before timing (`lucena-conformance/benches/comparison.rs`).

The walk and checked play run on two sets of positions. The wiki's six are repeated until a processor foresees their branches. The other set is 8,192 distinct positions of random games from a fixed seed, 263,431 legal moves, as a program that reads games or receives moves meets them: every library gets the same positions and the same moves, in the same shuffled order, and is checked to count and accept them all.

| Work | lucena | shakmaty | chess | cozy-chess |
|---|---|---|---|---|
| Perft, starting position, depth 5 (4,865,609 leaves) | 10.10 ms | 12.83 ms | 13.69 ms | 14.42 ms |
| Perft, Chess Programming Wiki position 2, depth 4 (4,085,603 leaves) | 7.60 ms | 11.32 ms | 8.47 ms | 8.94 ms |
| Legal moves of a distinct position, walked by a `for` loop | 156.6 ns | 160.5 ns | 154.3 ns | 106.8 ns |
| The same, walked by `for_each` | 128.6 ns | the same | the same | the same |
| A legal move of a distinct position, played checked | 22.2 ns | 32.5 ns | 110.9 ns | 24.3 ns |
| Legal moves of the wiki's six positions, walked by a `for` loop | 476 ns | 521 ns | 486 ns | 266 ns |
| The same, walked by `for_each` | 453 ns | the same | the same | the same |
| Every legal move of the wiki's six positions, played checked | 2.77 µs | 4.99 µs | 16.37 µs | 2.71 µs |

lucena's time over each library's:

| Work | over shakmaty's | over chess's | over cozy-chess's |
|---|---|---|---|
| Perft, starting position, depth 5 | 0.79 | 0.74 | 0.70 |
| Perft, position 2, depth 4 | 0.67 | 0.90 | 0.85 |
| Legal moves of distinct positions, by a `for` loop | 0.98 | 1.02 | 1.47 |
| Legal moves of distinct positions, by `for_each` | 0.80 | 0.83 | 1.20 |
| Legal moves of distinct positions, played checked | 0.68 | 0.20 | 0.92 |
| Legal moves of the six positions, by a `for` loop | 0.91 | 0.98 | 1.79 |
| Legal moves of the six positions, by `for_each` | 0.87 | 0.93 | 1.70 |
| Legal moves of the six positions, played checked | 0.55 | 0.17 | 1.02 |

cozy-chess is the faster at walking the legal moves, whose captured pieces its moves do not hold and lucena's do. lucena is the faster on both perfts, where the last level is counted and not walked, and at checked play on distinct positions; on the six the two are level. The ratios move by a few hundredths from one build to the next, as the code's layout changes.

lucena alone (`crates/lucena/benches/moves.rs`), same machine and build:

| Position | `legal_moves`, no move built | every legal move built and played with `play_unchecked` | every legal move played with `play` |
|---|---|---|---|
| Initial | 33.8 ns | 227 ns | 328 ns |
| Position 2 (Kiwipete) | 56.3 ns | 584 ns | 750 ns |
| Position 3 | 38.6 ns | 167 ns | 226 ns |
| Position 4 | 38.7 ns | 77.5 ns | 105 ns |
| Position 5 | 52.9 ns | 557 ns | 711 ns |
| Position 6 | 42.3 ns | 561 ns | 704 ns |

Perft alone: 10.00 ms for the starting position at depth 5, 7.49 ms for position 2 at depth 4. The first column is the median of nine short launches: from one launch to the next the same binary runs it at one of two speeds, about 4 ns apart.

### A move judged alone, and the walk of a whole list

`is_legal` judges the move by itself, where it generated the moves of the piece and looked for it among them; and `Moves` overrides `Iterator::fold`, with a loop for each kind of entry and the captured roles read from three sets of squares. Criterion medians of the comparison bench on the same machine and toolchain, the build before both (commit 0289da4) and the build with them (commit 9ce6e7c) run in turn, the mean of two runs' medians, which agree within 4.6 %:

| Work | before | after | change |
|---|---|---|---|
| A legal move of a distinct position, played checked | 33.6 ns | 22.2 ns | -33.9 % |
| Every legal move of the six positions, played checked | 4.74 µs | 2.77 µs | -41.6 % |
| Legal moves of a distinct position, walked by `for_each` | 157.0 ns | 128.6 ns | -18.1 % |
| Legal moves of the six positions, walked by `for_each` | 484 ns | 453 ns | -6.5 % |
| Legal moves of a distinct position, walked by a `for` loop | 157.1 ns | 156.6 ns | -0.3 % |
| Legal moves of the six positions, walked by a `for` loop | 482 ns | 476 ns | -1.3 % |
| Perft, starting position, depth 5 | 10.34 ms | 10.10 ms | -2.4 % |
| Perft, position 2, depth 4 | 7.66 ms | 7.60 ms | -0.8 % |

Each part has its share of the walk's gain. Without the three sets, the captured roles read from the board, `for_each` takes 1.20 ms over the 8,192 distinct positions and 409 ns over the six; with them, 1.06 ms and 451 ns: they win where the captures cannot be foreseen and lose where a processor has learnt them, and both forms are faster than the build before. They serve `fold` alone: read by `next` too, they took 4 % off a `for` loop over the distinct positions and added 26 % to one over the six.

### Built for x86-64-v3

Information, not the measure: a program built for every CPU does not run at these speeds. Criterion medians from `just bench-v3`, every library built with `-C target-cpu=x86-64-v3`, on the same machine, commit, toolchain and versions as above; the mean of two runs' medians, which agree within 2.4 %.

| Work | lucena | shakmaty | chess | cozy-chess | lucena's time over cozy-chess's |
|---|---|---|---|---|---|
| Perft, starting position, depth 5 | 9.12 ms | 12.42 ms | 12.25 ms | 12.63 ms | 0.72 |
| Perft, position 2, depth 4 | 6.44 ms | 11.00 ms | 7.70 ms | 7.44 ms | 0.87 |
| Legal moves of a distinct position, walked by a `for` loop | 155.7 ns | 160.4 ns | 155.2 ns | 106.6 ns | 1.46 |
| The same, walked by `for_each` | 126.9 ns | the same | the same | the same | 1.19 |
| A legal move of a distinct position, played checked | 22.0 ns | 31.0 ns | 112.6 ns | 23.4 ns | 0.94 |
| Legal moves of the six positions, walked by a `for` loop | 475 ns | 506 ns | 497 ns | 258 ns | 1.85 |
| The same, walked by `for_each` | 430 ns | the same | the same | the same | 1.67 |
| Every legal move of the six positions, played checked | 2.73 µs | 4.58 µs | 16.62 µs | 2.47 µs | 1.11 |

### The Zobrist hash kept in the position

Keeping the hash grows a position from 96 to 104 bytes and adds to `play_unchecked` the keys of the pieces taken off and put on, of the side to move and of the castling rights the move ends; the rights a move keeps are read from a table by square instead of a loop. Criterion medians of `crates/lucena/benches/moves.rs`, the build before the hash (commit 7cc0cfc) and the build with it (commit 6844867) run back to back on an AMD Ryzen 7 7840HS, rustc 1.99.0, the bench profile:

| Work | before | with the hash | change |
|---|---|---|---|
| Every legal move played with `play_unchecked`, initial position | 222.9 ns | 227.6 ns | +2.1 % |
| The same, position 2 (Kiwipete) | 565.3 ns | 581.1 ns | +2.8 % |
| The same, position 3 | 164.8 ns | 167.6 ns | +1.7 % |
| The same, position 4 | 78.2 ns | 81.8 ns | +4.6 % |
| The same, position 5 | 519.7 ns | 555.1 ns | +6.8 % |
| The same, position 6 | 542.3 ns | 564.6 ns | +4.1 % |
| Perft, initial position, depth 5 | 10.09 ms | 10.18 ms | +0.9 % |
| Perft, position 2, depth 4 | 7.48 ms | 7.48 ms | 0.0 % |

Run a few minutes apart, the same build's figures differ by up to 7 %; back to back, by about 1 %. A second round gave the same play figures within a point (position 5 at +8.2 %). Counted with `perf stat` in a loop outside criterion that plays every legal move of each position two million times, iterating the move list as the bench does, the build with the hash runs about 10 % fewer instructions a move and the same cycles within the noise (position 5: 48.5 cycles a move before, 48.8 with the hash). The criterion loop of position 5 runs 4.4 instructions a cycle against 5.0 before, at the same clock, which is where its 7 to 8 % come from; perft is unchanged.

### Zobrist hashing

Criterion medians on an AMD Ryzen 7 7840HS, commit 5caf878, rustc 1.99.0, the bench profile, criterion 0.8.2 and shakmaty 0.30.3, the comparison bench run twice around lucena's bench; the two runs of the comparison agree within 1.5 %. Each new position goes to `black_box` with its hash, so that no part of the play is left out. Each library answers its own way, on the PolyGlot table with the en passant file counted when the capture is legal, and its hashes are checked equal to the other's before timing (`lucena-conformance/benches/comparison.rs`). lucena reads the hash its position keeps with `zobrist()`, after `play_unchecked` in play; shakmaty computes the hash of a position from its board with `zobrist_hash`, and in play updates it from the move with `update_zobrist_hash` and plays the move on a copy, hashing the new position from scratch for the 3 moves of the 178 where the update gives none, double pawn pushes landing beside an enemy pawn.

| Work | lucena | shakmaty |
|---|---|---|
| The hash of each of the wiki's six positions | 2.26 ns | 62.3 ns |
| Every legal move of the six positions played and the new position's hash taken | 2.16 µs | 2.39 µs |

lucena takes 0.90 times shakmaty's time to play a move and hash the result, the work that compares like with like. For the hash of a position it takes 0.04 times shakmaty's time, which measures a hash kept and read against one computed from the board, not two ways of computing it: lucena pays for its hash in play, in the row above. None of the six positions has an en passant square, so lucena reads its kept hash without looking for a legal capture.

lucena alone (`crates/lucena/benches/zobrist.rs`), same build: the hash of each position, every legal move played with `play_unchecked` and its hash taken, and, for reference, `Position::from_setup`, lucena's only way to a hash without a position, which computes the hash from scratch together with the validation, the checkers and the pins.

| Position | `zobrist()` | every legal move played and hashed | `from_setup` |
|---|---|---|---|
| Initial | 605 ps | 237 ns | 41.0 ns |
| Position 2 (Kiwipete) | 607 ps | 547 ns | 42.5 ns |
| Position 3 | 605 ps | 178 ns | 32.7 ns |
| Position 4 | 604 ps | 79.1 ns | 40.6 ns |
| Position 5 | 604 ps | 528 ns | 38.4 ns |
| Position 6 | 604 ps | 531 ns | 39.2 ns |

### Notation

Criterion medians on an AMD Ryzen 7 7840HS, commit 3784dfc, rustc 1.99.0, the same bench profile and library versions; the comparison bench was run twice around lucena's notation bench, back to back, and its two runs agree within 2.4 %. Every legal move of the wiki's six positions is written as SAN with its suffix into one buffer cleared before each move; the SAN and the UCI of every legal move, prepared before timing, are read and converted to the legal move. lucena uses `San::from_move`, `San::parse` and `to_move`, `Uci::parse` and `to_move`; shakmaty `SanPlus::from_move`, `SanPlus::from_ascii` and `San::to_move`, `UciMove::from_ascii` and `to_move`; chess `ChessMove::from_san`, and `ChessMove::from_str` then `Board::legal` (`lucena-conformance/benches/comparison.rs`).

| Work | lucena | shakmaty | chess |
|---|---|---|---|
| Every legal move of the six positions written as SAN | 5.88 µs | 7.28 µs | no SAN writer |
| The SAN of every legal move converted to the move | 3.03 µs | 5.00 µs | 28.31 µs |
| The UCI of every legal move converted to the move | 2.58 µs | 3.84 µs | 17.48 µs |

lucena takes 0.81 times shakmaty's time to write SAN, 0.61 times to convert SAN, and 0.67 times to convert UCI. chess refuses the four promotions with capture `dxc8=Q`, `dxc8=R`, `dxc8=B` and `dxc8=N` of position 5, and returns an error for them inside its timing.

lucena alone (`crates/lucena/benches/notation.rs`), same machine and build:

| Position | every legal move written as SAN | its SAN converted to the move | its UCI converted to the move |
|---|---|---|---|
| Initial | 492 ns | 345 ns | 267 ns |
| Position 2 (Kiwipete) | 1.58 µs | 861 ns | 971 ns |
| Position 3 | 450 ns | 235 ns | 265 ns |
| Position 4 | 186 ns | 99.9 ns | 106 ns |
| Position 5 | 1.37 µs | 816 ns | 837 ns |
| Position 6 | 1.54 µs | 722 ns | 880 ns |

The UCI medians of this bench move with the layout of its binary: on the same conversion code, a build that adds a function elsewhere in lucena gave them up to 13 % slower, with intervals ten times wider. Counted with `perf stat` in a loop outside criterion that converts every legal move of the six positions, the SAN already parsed or the UCI prepared, the conversion takes 61 cycles from SAN and 66 from UCI.

### PGN reading

Criterion medians on an Apple M5 Pro, commit f0a1cea, rustc 1.101.0, the bench profile, criterion 0.8.2 with one second of warm-up and three of measurement, pgn-reader 0.29.2 and shakmaty 0.30.3; the comparison bench was run twice around edwards's bench, back to back, the figures being the mean of the two runs' medians, which agree within 2.5 %. The input is the corpus of the conformance tests, `lucena-conformance/tests/fixtures/sample.pgn`: 10,686,968 bytes, 14,280 games, 164,062 tags and 1,213,250 moves, two comments and no NAG or variation. In tokenizing, each library reads it with a visitor touching every event and counting it, the counts checked equal before timing (pgn-reader reads two of the games as two each, `lucena-conformance/tests/pgn.rs`). In replaying, every game's main line is converted move by move to the legal move and played: by lucena's `Replay`, and by pgn-reader's visitor converting each SAN with shakmaty's `San::to_move` and playing it with `play_unchecked`; the moves played and every game's final position, by its Zobrist hash, are checked equal before timing (`lucena-conformance/benches/comparison.rs`). Games a second are the 14,280 games over the median.

| Work | lucena | pgn-reader | lucena's time over pgn-reader's |
|---|---|---|---|
| Tokenizing the corpus | 12.67 ms, 804.2 MiB/s, 1,126,805 games/s | 21.05 ms, 484.1 MiB/s, 678,272 games/s | 0.60 |
| Replaying its main lines | 37.66 ms, 270.6 MiB/s, 379,132 games/s | 44.40 ms, 229.6 MiB/s, 321,647 games/s | 0.85 |

lucena takes 0.60 times pgn-reader's time to read the corpus and 0.85 times to replay it. Replaying costs lucena 24.99 ms more than tokenizing, and pgn-reader with shakmaty 23.34 ms. The ratios depend on the machine: on an AMD Ryzen 7 7840HS, at commit 9bcb31f with rustc 1.99.0, they are 0.93 and 0.92.

lucena alone (`crates/edwards/benches/reading.rs`), same machine and build: tokenizing the corpus 12.57 ms (810.6 MiB/s), replaying it 37.23 ms (273.7 MiB/s).

The tokenizer runs at about four instructions a cycle, so its speed follows the instructions it executes, and those follow what the compiler inlines into the reader's loop, which differs from one binary to another. The scans of blanks, words and tag values, the reading of a move alone and the common shapes of a SAN are therefore inlined explicitly, and their rare cases kept out of line. Counted with `perf stat` on the AMD Ryzen 7 7840HS in a loop outside criterion that tokenizes the corpus once a pass, at commit b4e4a88, lucena takes 81M cycles and 337M instructions a pass, pgn-reader 84M cycles and 339M instructions.

### PGN games skipped

A program that chooses games by their tags skips the movetext of the others with `Skip` from `begin_movetext`. Criterion medians of the same runs, on the same machine and build: the same corpus read with a visitor touching every tag and skipping every movetext, the games and tags checked equal before timing (`lucena-conformance/benches/comparison.rs`), the figures being the mean of two runs' medians, which agree within 2.1 %.

| Work | lucena | pgn-reader | lucena's time over pgn-reader's |
|---|---|---|---|
| The corpus read for its tags, every movetext skipped | 3.70 ms, 2.69 GiB/s, 3.86 million games/s | 3.86 ms, 2.58 GiB/s, 3.70 million games/s | 0.96 |

lucena alone (`crates/edwards/benches/reading.rs`), same machine, rustc 1.99.0, its build that splits a skipped movetext into words (commit 844140f) run between two runs of the build that passes over it in one scan (commit a48f17b):

| Work | split into words | in one scan | change |
|---|---|---|---|
| The corpus read for its tags, every movetext skipped | 10.97 ms | 3.99 ms | -64 % |
| Tokenizing the corpus | 13.68 ms | 13.03 ms | -5 % |
| Replaying its main lines | 39.75 ms | 39.61 ms | -0.4 % |

The one scan leaves the reader's loop unchanged: tokenizing and replaying move with the layout of the build, by a few percent.

### Importing a PGN file

`luigi` reads a file into memory, finds where its games start in one pass of the reader, and hands them in groups to threads that copy the tags and the movetext of each (`docs/decisions/0018-luigi-cuts-games-where-the-reader-does.md`). The shortest of four runs of `crates/luigi/examples/bench_simplified.rs` on an Apple M5 Pro, commit 8266466, rustc 1.101.0, in release mode, on the corpus above written 40 times over (408 MiB, 571,200 games), the file already in the system's cache:

| Threads | Time | Throughput |
|---|---|---|
| 1 | 0.863 s | 472 MiB/s |
| 4 | 0.330 s | 1,236 MiB/s |
| 8 | 0.236 s | 1,724 MiB/s |

The pass that finds the games takes about 0.16 s and runs on one thread at a time, beside the reading of the games already found, so it bounds what more threads bring. Mapping the file instead of reading it into memory changes the time by less than 2 %.

### Published perft counts

`just perft`, every published count of `lucena-conformance/tests/fixtures/` (about 17 billion leaves, counted in bulk, one thread per position): 14.9 s of tests on an AMD Ryzen 7 7840HS, commit 1266366, rustc 1.99.0.
