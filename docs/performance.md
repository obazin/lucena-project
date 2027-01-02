# Performance

How fast are lucena, edwards and luigi, where do they lose, and how can anyone check? This page answers with figures, each with the machine, the commit and the way it was taken. `docs/evaluation.md` takes the same figures and asks why.

## The short version

**Not doing the work is the best optimisation here.** Ask whether a position has a legal move, and lucena stops at the first one it finds. On an AMD Ryzen 7 7840HS:

```text
cozy-chess    4.1 ns  ▌
lucena        5.5 ns  ▋
chess        73.3 ns  █████████▊
shakmaty    149.4 ns  ████████████████████
```

The same idea runs through the rest. A count of the moves builds none of them, where shakmaty builds them all to count them: perft takes 0.66 to 0.78 of its time. The moves of one square take 0.12 of the time of cutting them from the whole.

**Handing over every move is where lucena trails.** Walking them all one by one, cozy-chess leads:

```text
cozy-chess                    107.1 ns  ██████████████
lucena, given to a function   119.2 ns  ███████████████▌
lucena, by `for_each`         133.6 ns  █████████████████▍
lucena, by a `for` loop       151.1 ns  ███████████████████▋
chess                         154.0 ns  ████████████████████
shakmaty                      160.2 ns  ████████████████████▉
```

**The machine is part of every result.** To read all the tokens of a PGN corpus, edwards takes 0.60 of pgn-reader's time on an Apple M5 Pro and 0.97 on the Ryzen. For the tags alone it leads on the first, 0.73, and trails on the second, 1.19. A ratio measured on one processor is a fact about that processor.

## What is measured

The hot paths of `.claude/rules/performance.md`: legal move generation, `play`, legality checks, Zobrist hashing, SAN and UCI conversion, and PGN reading. Each is measured with criterion benchmarks: those of each crate's `benches` directory for lucena alone, and a comparison bench in `lucena-conformance/` running the same work on lucena and other libraries on the same machine: shakmaty, chess and cozy-chess for perft, the legal moves, a part of them, play, SAN and UCI, but for chess, which writes no SAN; shakmaty alone for the hash, chess's being another and cozy-chess's not compared; and, on edwards, pgn-reader for PGN reading. The import of a PGN file by `luigi`, no hot path of the rule, is timed by one of its examples.

## How to measure it again

`just bench` runs every benchmark in release mode with fat LTO. A figure is recorded with the machine, the commit and the toolchain; a comparison is only made between figures of one machine. Each library is built with the features `lucena-conformance/Cargo.toml` gives it and no `target-cpu` flag, since the speed must hold on every build and CPU; cozy-chess runs with its default features, so without PEXT.

`just bench-v3` runs the comparison bench with every library built for x86-64-v3 (AVX2, BMI2), in a target directory of its own. Its figures are information, not the measure.

Between two revisions, `just performance <revision>` counts the instructions each hot path runs (`lucena-conformance/examples/workloads.rs`), builds the earlier revision beside the working tree, and fails when one runs over 5 % more. CI does it on every change to `main`. It counts instructions, with valgrind on Linux and the processor's counter on macOS, because the time of one build on a shared machine moves by more than the slowdown looked for. An instruction count is no time: it does not see a cache miss or a mispredicted branch, so a figure of this page comes from `just bench`, and so does the proof of an optimisation.

## Figures

Criterion medians of the comparison bench on an AMD Ryzen 7 7840HS, commit cdd4d06, rustc 1.101.0, the bench profile (fat LTO, one codegen unit), criterion 0.8.2 with one second of warm-up and three of measurement, shakmaty 0.30.3, chess 3.2.0, cozy-chess 0.3.4 and pgn-reader 0.29.2; the figures are the mean of two runs' medians, which agree within 3 %, but for lucena's writing of SAN and its SAN converted to the move (7 %), shakmaty's captures (6 %), and the moves of one square, cozy-chess's answer to whether there is a move and lucena's SAN without its suffix (4 %). The PGN figures of the Ryzen are those of commit df2437d, which changes the reader alone. Each library is used through its public API, and its answers are checked against the others' before timing (`lucena-conformance/benches/comparison.rs`):

- each perft counts the last level in bulk;
- the legal moves are generated and every move walked, by a `for` loop for lucena and, on their own rows, by the `for_each` of its iterator and by `try_for_each_legal_move`, which gives each move to a function without a list, as cozy-chess gives its sets;
- in checked play each legal move is played after a legality check, by lucena's `play`, which checks the move it plays, and by cozy-chess's `is_legal` then `play_unchecked` on a copy of the board;
- the captures are those of a piece on the destination: lucena's `legal_captures` and shakmaty's list of captures hold en passant, chess and cozy-chess keep the destinations the opponent holds, so without it;
- one square's moves are generated alone by lucena's `legal_moves_from`, and as a list by `legal_moves_within`, and by cozy-chess, and filtered from all the moves by the others;
- whether there is a legal move is answered by lucena's `has_legal_move` and by cozy-chess at the first piece that has one, and by the others once every piece's moves are generated.

The walk and checked play run on two sets of positions, the other works on moves on the second. The wiki's six are repeated until a processor foresees their branches. The other set is 8,192 distinct positions of random games from a fixed seed, 263,431 legal moves, as a program that reads games or receives moves meets them: every library gets the same positions and the same moves, in the same shuffled order, and is checked to count and accept them all.

| Work | lucena | shakmaty | chess | cozy-chess |
|---|---|---|---|---|
| Perft, starting position, depth 5 (4,865,609 leaves) | 9.99 ms | 12.82 ms | 13.74 ms | 14.47 ms |
| Perft, Chess Programming Wiki position 2, depth 4 (4,085,603 leaves) | 7.49 ms | 11.32 ms | 8.47 ms | 8.95 ms |
| Legal moves of a distinct position, walked by a `for` loop | 151.1 ns | 160.2 ns | 154.0 ns | 107.1 ns |
| The same, walked by `for_each` | 133.6 ns | the same | the same | the same |
| The same, given to a function without a list | 119.2 ns | the same | the same | the same |
| Legal moves of the wiki's six positions, walked by a `for` loop | 478 ns | 519 ns | 486 ns | 264 ns |
| The same, walked by `for_each` | 462 ns | the same | the same | the same |
| The same, given to a function without a list | 323 ns | the same | the same | the same |
| Captures of a distinct position | 73.3 ns | 213.2 ns | 103.0 ns | 77.8 ns |
| Moves of one square of a distinct position | 15.3 ns | 191.7 ns | 164.1 ns | 12.9 ns |
| The same, as a list | 32.3 ns | the same | the same | makes none |
| Whether a distinct position has a legal move | 5.5 ns | 149.4 ns | 73.3 ns | 4.1 ns |
| A legal move of a distinct position, played unchecked | 14.9 ns | 12.2 ns | 18.5 ns | 20.6 ns |
| A legal move of a distinct position, played checked | 22.3 ns | 32.0 ns | 110.1 ns | 24.5 ns |
| Every legal move of the wiki's six positions, played checked | 2.76 µs | 5.01 µs | 16.43 µs | 2.71 µs |

lucena's time over each library's:

| Work | over shakmaty's | over chess's | over cozy-chess's |
|---|---|---|---|
| Perft, starting position, depth 5 | 0.78 | 0.73 | 0.69 |
| Perft, position 2, depth 4 | 0.66 | 0.88 | 0.84 |
| Legal moves of distinct positions, by a `for` loop | 0.94 | 0.98 | 1.41 |
| Legal moves of distinct positions, by `for_each` | 0.83 | 0.87 | 1.25 |
| Legal moves of distinct positions, given to a function | 0.74 | 0.77 | 1.11 |
| Legal moves of the six positions, by a `for` loop | 0.92 | 0.98 | 1.81 |
| Legal moves of the six positions, by `for_each` | 0.89 | 0.95 | 1.75 |
| Legal moves of the six positions, given to a function | 0.62 | 0.66 | 1.22 |
| Captures of distinct positions | 0.34 | 0.71 | 0.94 |
| Moves of one square of distinct positions | 0.08 | 0.09 | 1.19 |
| Whether distinct positions have a legal move | 0.04 | 0.08 | 1.33 |
| Legal moves of distinct positions, played unchecked | 1.22 | 0.80 | 0.72 |
| Legal moves of distinct positions, played checked | 0.70 | 0.20 | 0.91 |
| Legal moves of the six positions, played checked | 0.55 | 0.17 | 1.02 |

`docs/evaluation.md` explains these ratios by what each library's functions promise. They move by a few hundredths from one build to the next, as the code's layout changes, and further from one machine to another. The same bench run four times on an Apple M5 Pro gives, for the works whose ratio moves the most or changes side, the walks of the legal moves at commit cdd4d06, one square's moves, SAN and UCI at commit 9a19751, the captures and whether a move exists at commit 4edb540, and the others at commit 2d32108:

| Work | on the Ryzen | on the Apple M5 Pro |
|---|---|---|
| Perft, starting position, depth 5, over chess's | 0.73 | 0.88 to 0.96 |
| Legal moves of distinct positions, by a `for` loop, over chess's | 0.98 | 0.97 to 1.00 |
| Captures of distinct positions, over cozy-chess's | 0.94 | 1.03 to 1.06 |
| Moves of one square of distinct positions, over cozy-chess's | 1.19 | 1.36 to 1.37 |
| Whether distinct positions have a legal move, over cozy-chess's | 1.33 | 1.80 to 1.81 |
| Legal moves of distinct positions, by `for_each`, over cozy-chess's | 1.25 | 1.12 to 1.14 |
| Legal moves of distinct positions, given to a function, over cozy-chess's | 1.11 | 1.02 to 1.03 |
| Legal moves of the six positions, given to a function, over cozy-chess's | 1.22 | 1.60 to 1.63 |
| Legal moves of distinct positions, played checked, over shakmaty's | 0.70 | 0.78 to 0.85 |
| SAN converted to the move, over cozy-chess's | 1.13 | 0.83 to 0.87 |
| UCI converted to the move, over cozy-chess's | 1.11 | 0.90 to 0.99 |

lucena alone (`crates/lucena/benches/moves.rs`), same machine and toolchain, commit 9ce6e7c:

| Position | `legal_moves`, no move built | every legal move built and played with `play_unchecked` | every legal move played with `play` |
|---|---|---|---|
| Initial | 33.8 ns | 227 ns | 328 ns |
| Position 2 (Kiwipete) | 56.3 ns | 584 ns | 750 ns |
| Position 3 | 38.6 ns | 167 ns | 226 ns |
| Position 4 | 38.7 ns | 77.5 ns | 105 ns |
| Position 5 | 52.9 ns | 557 ns | 711 ns |
| Position 6 | 42.3 ns | 561 ns | 704 ns |

Perft alone: 10.00 ms for the starting position at depth 5, 7.49 ms for position 2 at depth 4. The first column is the median of nine short launches: from one launch to the next the same binary runs it at one of two speeds, about 4 ns apart.

### Judging a move without looking for it

To know whether a move is legal, there is no need to list the legal ones. Judging it by itself takes a third off a checked move.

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

Each part has its share of the walk's gain. Without the three sets, the captured roles read from the board, `for_each` takes 1.20 ms over the 8,192 distinct positions and 409 ns over the six; with them, 1.06 ms and 451 ns: they win where the captures cannot be foreseen and lose where a processor has learnt them, and both forms are faster than the build before.

### The price of asking for one move at a time

A `for` loop asks for one move, then another, and the walk must remember its place each time. Working out once what a piece's moves share makes that cheaper, much more so on the Apple than on the Ryzen; giving up the list makes it cheaper still.

`Moves::next` works out what the moves of an entry share when it reaches the entry, and is inlined in the caller's loop; `try_for_each_legal_move` gives each move to a function and makes no list. The build before both (commit 2923300) and the build with them (commit cdd4d06) were run in turn on the Ryzen, the mean of two runs' medians, which agree within 2.2 %, and on an Apple M5 Pro, the mean of four:

| Walk of the legal moves | Ryzen, before | after | change | Apple, before | after | change |
|---|---|---|---|---|---|---|
| A distinct position, by a `for` loop | 157.1 ns | 151.1 ns | -3.8 % | 119.2 ns | 93.5 ns | -22 % |
| A distinct position, by `for_each` | 129.3 ns | 133.6 ns | +3.3 % | 83.4 ns | 82.2 ns | -1.4 % |
| A distinct position, given to a function | no such function | 119.2 ns | | no such function | 74.6 ns | |
| The six positions, by a `for` loop | 481 ns | 478 ns | -0.6 % | 359 ns | 314 ns | -12 % |
| The six positions, by `for_each` | 454 ns | 462 ns | +1.6 % | 274 ns | 277 ns | +1.0 % |
| The six positions, given to a function | no such function | 323 ns | | no such function | 269 ns | |

The gain of the `for` loop is mostly the Apple's; why the Ryzen gains so much less is not known. How `next` reads the captured role was chosen on the Ryzen, where each way was run beside the build before, which took 160.1 ns and 483 ns:

| The captured role in `next` | A distinct position | The six positions |
|---|---|---|
| Read from the board | 167.2 ns | 492 ns |
| Read from three sets of squares | 148.1 ns | 544 ns |
| The same, an empty square told apart first | 152.6 ns | 478 ns |

The last is the one kept: it alone is slower on neither set of positions.

What a list costs was measured on the Apple, on the distinct positions, the first two rows in a copy of lucena that is not kept:

| Step | lucena | cozy-chess |
|---|---|---|
| The sets of destinations found, no move built | 15.9 ns | 18.8 ns |
| The list filled, not walked | 32 ns | makes none |
| Each move given to a function | 74.6 ns | 72.5 ns |

### Asking for less

The largest gains of this page come from here: a caller who wants a part does not pay for the whole.

`legal_moves_from`, `legal_moves_within`, `legal_captures`, `has_legal_move` and `San::from_move_without_suffix` give a part of what `legal_moves` and `San::from_move` give, without computing the rest (`docs/decisions/0024-the-api-exposes-contracts-and-presumes-no-use.md`). From the same runs as the first table, the part cut from the whole beside the part asked for:

| Work | cut from the whole | asked for alone | share |
|---|---|---|---|
| Captures of a distinct position | 149.1 ns | 73.3 ns | 0.49 |
| Moves of one square of a distinct position | 126.0 ns | 15.3 ns | 0.12 |
| Whether a distinct position has a legal move | 51.5 ns | 5.5 ns | 0.11 |
| Every legal move of the six positions written as SAN, its suffix not wanted | 4.53 µs | 2.75 µs | 0.61 |

The SAN row writes the text too, the same cost on both sides. Without it, on an Apple M5 Pro, a move is named in 2.6 ns by `San::from_move_without_suffix` and in 7.8 ns by `San::from_move`: a share of 0.33.

What the whole answers cost was measured with the build before these functions (commit 8a9d918) run in turn with the build that has them (commit 56a603f), two passes each. Writing SAN with its suffix takes 4.73 µs instead of 6.06, 22 % less, its text written at once and the check's reply looked for by `has_legal_move`. The other works move by less than 2.5 %, but for three rows: SAN converted to the move, 3.6 % less; every legal move of the six positions played checked, 4.7 % less, whose two passes before differ by 12 %; and the walk of a distinct position by a `for` loop, 4.3 % more, 167.1 ns instead of 160.2, where the walk of the six positions does not move. That walk takes 2 % more on an Apple M5 Pro too, launch after launch. It runs the same number of instructions as before (`just performance`), so the difference is one of the code's layout, not of its work: commit 9a19751, which leaves that walk as it is, takes 157.0 ns.

### One square: what a list costs

A list can be kept, counted and walked again. For a single piece, that costs more than finding its moves.

`legal_moves_from` gives a piece's destinations as they are found; `legal_moves_within` puts them in a `MoveList`, 440 bytes for a single entry. On an Apple M5 Pro, on the 8,192 distinct positions, each step timed in a copy of lucena that is not kept:

| Moves of one square | lucena | cozy-chess |
|---|---|---|
| The set of destinations found | 5.8 ns | 4.8 ns |
| The list filled, not walked | 14.7 ns | makes none |
| The list filled and walked by `for_each` | 20.0 ns | makes none |
| Walked without a list | 10.2 ns | 7.2 ns |
| Walked without a list, the captured role left out | 8.2 ns | its moves hold none |

The build before `legal_moves_from` (commit a64d5d8) and the build with it (commit 9a19751) were run in turn on the Ryzen, two passes each. The moves of one square take 15.3 ns instead of 29.4, and a UCI move, looked up among them, 22 % less time. A SAN move takes 1.9 % more, with 1.3 % fewer instructions. The list of one square's moves, filled from the same value, runs 3.8 % more instructions, and takes 30.7 ns in one pass and 35.4 ns in the other, instead of 29.4.

### What nobody can avoid paying

Some promises are kept for every caller, whether or not they want them. This is their price.

Each part of a contract was taken out of a copy of lucena, and the copy timed beside the original on an Apple M5 Pro, on the 8,192 distinct positions, 32.2 moves each; the copies are not kept.

| What is paid for | with | without | share |
|---|---|---|---|
| The captured piece, in a `for_each` walk of a position | 104.6 ns | 100.6 ns | 4 % |
| The hash, in `play_unchecked` | 10.3 ns | 9.4 ns | 9 % |
| The checkers and the pins, in `play_unchecked` | 10.3 ns | 6.4 ns | 38 % |

### Built for x86-64-v3

Information, not the measure: a program built for every CPU does not run at these speeds. Criterion medians from `just bench-v3`, every library built with `-C target-cpu=x86-64-v3`, on the same machine, toolchain and versions as above, commit 9ce6e7c; the mean of two runs' medians, which agree within 2.4 %.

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

### The hash: paid for at every move, then read

A position that carries its hash pays a little each time a move is played, and next to nothing when the hash is asked for.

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

### Hashing, beside shakmaty

shakmaty computes the hash when asked; lucena has it already. So the fair race is a move played and then hashed, and lucena wins it by a tenth.

From the same runs as the first table. Each new position goes to `black_box` with its hash, so that no part of the play is left out. Each library answers its own way, on the PolyGlot table with the en passant file counted when the capture is legal, and its hashes are checked equal to the other's before timing (`lucena-conformance/benches/comparison.rs`). lucena reads the hash its position keeps with `zobrist()`, after `play_unchecked` in play; shakmaty computes the hash of a position from its board with `zobrist_hash`, and in play updates it from the move with `update_zobrist_hash` and plays the move on a copy, hashing the new position from scratch for the 3 moves of the 178 where the update gives none, double pawn pushes landing beside an enemy pawn.

| Work | lucena | shakmaty |
|---|---|---|
| The hash of each of the wiki's six positions | 2.85 ns | 62.7 ns |
| Every legal move of the six positions played and the new position's hash taken | 2.12 µs | 2.37 µs |

lucena takes 0.90 times shakmaty's time to play a move and hash the result, the work that compares like with like. For the hash of a position it takes 0.05 times shakmaty's time (2.26 ns in the build of commit 2923300, whose hash is the same code), which measures a hash kept and read against one computed from the board, not two ways of computing it: lucena pays for its hash in play, in the row above. None of the six positions has an en passant square, so lucena reads its kept hash without looking for a legal capture.

lucena alone (`crates/lucena/benches/zobrist.rs`), same machine, commit 5caf878, rustc 1.99.0: the hash of each position, every legal move played with `play_unchecked` and its hash taken, and, for reference, `Position::from_setup`, lucena's only way to a hash without a position, which computes the hash from scratch together with the validation, the checkers and the pins.

| Position | `zobrist()` | every legal move played and hashed | `from_setup` |
|---|---|---|---|
| Initial | 605 ps | 237 ns | 41.0 ns |
| Position 2 (Kiwipete) | 607 ps | 547 ns | 42.5 ns |
| Position 3 | 605 ps | 178 ns | 32.7 ns |
| Position 4 | 604 ps | 79.1 ns | 40.6 ns |
| Position 5 | 604 ps | 528 ns | 38.4 ns |
| Position 6 | 604 ps | 531 ns | 39.2 ns |

### Notation: writing SAN, reading SAN and UCI

The `+` at the end of a move is one character and more than a third of the work: to know whether to write it, the move is played and, on a check, a reply is looked for. Without the sign, lucena writes SAN in 0.61 of the time.

From the same runs as the first table. Every legal move of the wiki's six positions is written as SAN with its suffix into one buffer cleared before each move, and by lucena and shakmaty without it too; the SAN and the UCI of every legal move, prepared before timing, are read and converted to the legal move. lucena uses `San::from_move`, or `San::from_move_without_suffix`, `San::parse` and `to_move`, `Uci::parse` and `to_move`; shakmaty `SanPlus::from_move`, or `San::from_move` without the suffix, `SanPlus::from_ascii` and `San::to_move`, `UciMove::from_ascii` and `to_move`; chess `ChessMove::from_san`, and `ChessMove::from_str` then `Board::legal`; cozy-chess `display_san_move`, `parse_san_move`, and `parse_uci_move` then `Board::is_legal` (`lucena-conformance/benches/comparison.rs`).

| Work | lucena | shakmaty | chess | cozy-chess |
|---|---|---|---|---|
| Every legal move of the six positions written as SAN | 4.53 µs | 7.38 µs | no SAN writer | 7.78 µs |
| The same without the suffix | 2.75 µs | 3.75 µs | no SAN writer | not offered |
| The SAN of every legal move converted to the move | 3.01 µs | 5.10 µs | 27.74 µs | 2.65 µs |
| The UCI of every legal move converted to the move | 2.00 µs | 3.98 µs | 17.45 µs | 1.79 µs |

lucena's time over each library's:

| Work | over shakmaty's | over chess's | over cozy-chess's |
|---|---|---|---|
| Moves written as SAN | 0.61 | no SAN writer | 0.58 |
| Moves written as SAN without the suffix | 0.73 | no SAN writer | not offered |
| SAN converted to the move | 0.59 | 0.11 | 1.13 |
| UCI converted to the move | 0.50 | 0.11 | 1.11 |

chess refuses the four promotions with capture `dxc8=Q`, `dxc8=R`, `dxc8=B` and `dxc8=N` of position 5, and returns an error for them inside its timing.

lucena alone (`crates/lucena/benches/notation.rs`), same machine, commit 3784dfc, rustc 1.99.0:

| Position | every legal move written as SAN | its SAN converted to the move | its UCI converted to the move |
|---|---|---|---|
| Initial | 492 ns | 345 ns | 267 ns |
| Position 2 (Kiwipete) | 1.58 µs | 861 ns | 971 ns |
| Position 3 | 450 ns | 235 ns | 265 ns |
| Position 4 | 186 ns | 99.9 ns | 106 ns |
| Position 5 | 1.37 µs | 816 ns | 837 ns |
| Position 6 | 1.54 µs | 722 ns | 880 ns |

The UCI medians of this bench move with the layout of its binary: on the same conversion code, a build that adds a function elsewhere in lucena gave them up to 13 % slower, with intervals ten times wider. Counted with `perf stat` in a loop outside criterion that converts every legal move of the six positions, the SAN already parsed or the UCI prepared, the conversion takes 61 cycles from SAN and 66 from UCI.

### Reading PGN

The corpus is 14,280 real games. For every token of it edwards leads on both machines, by a lot on one and by a hair on the other.

Criterion medians on an Apple M5 Pro, commit f0a1cea, rustc 1.101.0, the bench profile, criterion 0.8.2 with one second of warm-up and three of measurement, pgn-reader 0.29.2 and shakmaty 0.30.3; the comparison bench was run twice around edwards's bench, back to back, the figures being the mean of the two runs' medians, which agree within 2.5 %. The input is the corpus of the conformance tests, `lucena-conformance/tests/fixtures/sample.pgn`: 10,686,968 bytes, 14,280 games, 164,062 tags and 1,213,250 moves, two comments and no NAG or variation. In tokenizing, each library reads it with a visitor touching every event and counting it, the counts checked equal before timing (pgn-reader reads two of the games as two each, `lucena-conformance/tests/pgn.rs`). In replaying, every game's main line is converted move by move to the legal move and played: by lucena's `Replay`, and by pgn-reader's visitor converting each SAN with shakmaty's `San::to_move` and playing it with `play_unchecked`; the moves played and every game's final position, by its Zobrist hash, are checked equal before timing (`lucena-conformance/benches/comparison.rs`). Games a second are the 14,280 games over the median.

| Work | lucena | pgn-reader | lucena's time over pgn-reader's |
|---|---|---|---|
| On the Apple M5 Pro: tokenizing the corpus | 12.67 ms, 804.2 MiB/s, 1,126,805 games/s | 21.05 ms, 484.1 MiB/s, 678,272 games/s | 0.60 |
| Replaying its main lines | 37.66 ms, 270.6 MiB/s, 379,132 games/s | 44.40 ms, 229.6 MiB/s, 321,647 games/s | 0.85 |
| On the AMD Ryzen 7 7840HS: tokenizing the corpus | 15.71 ms, 648.8 MiB/s | 16.13 ms, 632.0 MiB/s | 0.97 |
| Replaying its main lines | 53.33 ms, 191.1 MiB/s | 60.58 ms, 168.2 MiB/s | 0.88 |

The ratios depend on the machine: to read the corpus lucena takes 0.60 times pgn-reader's time on the Apple and 0.97 times on the Ryzen, and to replay it 0.85 and 0.88 times. The Ryzen's figures are from the same machine and method as the first table, at commit df2437d, its two runs within 4 % for pgn-reader's replay and 1 % for the others.

lucena alone (`crates/edwards/benches/reading.rs`), on the Apple M5 Pro, same build: tokenizing the corpus 12.57 ms (810.6 MiB/s), replaying it 37.23 ms (273.7 MiB/s).

The tokenizer runs at about four instructions a cycle, so its speed follows the instructions it executes, and those follow what the compiler inlines into the reader's loop, which differs from one binary to another. The scans of blanks, words and tag values, the reading of a move alone and the common shapes of a SAN are therefore inlined explicitly, and their rare cases kept out of line. Counted with `perf stat` on the AMD Ryzen 7 7840HS in a loop outside criterion that tokenizes the corpus once a pass, at commit b4e4a88, lucena takes 81M cycles and 337M instructions a pass, pgn-reader 84M cycles and 339M instructions.

### Skipping games: the price of a promise

Skipping looks like the easy case, and is the one where a promise shows most: in edwards a game skipped ends at the same byte as a game read. pgn-reader promises something else, which can be searched for faster, and on the Ryzen it leads.

A program that chooses games by their tags skips the movetext of the others with `Skip` from `begin_movetext`. Criterion medians on both machines at commit df2437d: the same corpus read with a visitor touching every tag and skipping every movetext, the games and tags checked equal before timing (`lucena-conformance/benches/comparison.rs`), the figures being the mean of two runs' medians, which agree within 1 %.

| Work | lucena | pgn-reader | lucena's time over pgn-reader's |
|---|---|---|---|
| On the Apple M5 Pro | 2.81 ms, 3.54 GiB/s, 5.08 million games/s | 3.86 ms, 2.58 GiB/s, 3.70 million games/s | 0.73 |
| On the AMD Ryzen 7 7840HS | 3.60 ms, 2.76 GiB/s, 3.97 million games/s | 3.02 ms, 3.30 GiB/s, 4.73 million games/s | 1.19 |

On the Ryzen pgn-reader is the faster. The two do not promise the same end of a game: a movetext pgn-reader skips ends at the first empty line, or line starting with `[`, outside a comment, so it goes from one line feed to the next with the vectorised searches of `memchr`; one lucena skips ends where it ends when read, at its result or at the next game's tags, so lucena looks at every byte for the nine that may matter, one in 175 in this corpus's movetexts (`crates/edwards/src/tokens/skipping.rs`). This is read from the two sources; how much of the difference it makes was not measured.

lucena looks at the first eight bytes one by one, then at sixteen at a time. The build that looks at every byte alone (commit 45c214f) and the build with the blocks (commit df2437d), by `crates/edwards/benches/reading.rs`, run in turn, the mean of two runs' medians on the Ryzen, which agree within 3 %, and of three on the Apple:

| Movetexts skipped | Ryzen, one by one | in blocks | change | Apple, one by one | in blocks | change |
|---|---|---|---|---|---|---|
| The corpus | 4.19 ms | 3.53 ms | -16 % | 3.67 ms | 2.80 ms | -24 % |
| The corpus with a variation after every move | 13.51 ms | 13.80 ms | +2.1 % | 10.61 ms | 11.05 ms | +4.1 % |

The blocks gain where the bytes that may matter are 24 bytes apart or more, and cost where they are nearer: on the Apple, 6 to 7 % with a variation of three moves after every black move, up to 6 % with a clock comment after every move, and 29 % on a text made for the worst case, a parenthesis every 8 bytes. Testing the first eight through a slice of them gives 3.40 ms for the first row on the Ryzen and 14.46 ms for the second, 7 % more than one by one, so they are tested by a loop. What is left is mostly the tags: the corpus with each movetext cut to a result takes 1.96 ms on the Ryzen and 1.46 ms on the Apple, timed in a copy that is not kept. Reading the corpus one by one, the comparison bench gave from 1.42 to 1.76 times pgn-reader's time on the Ryzen from one build to another, for the same reader.

**With the feature `neon`, on `AArch64`**, the blocks are of sixty-four bytes, and the scan gives the very byte that may matter instead of looking for it one by one (`docs/decisions/0027-neon-is-a-feature-of-edwards.md`). On the Apple M5 Pro, version 0.1.2 and the scan, rustc 1.101.0, built without the feature and with it, run in turn. The first three rows are the mean of four runs' medians of `crates/edwards/benches/reading.rs`, with half a second of warm-up and one of measurement; the runs agree within 2.2 %, but for the second row with the feature, within 9.3 %. The others are the shortest of 40 passes, the mean of two runs, which agree within 1 %, by a program that is not kept:

| Work | without `neon` | with `neon` | change |
|---|---|---|---|
| The corpus read for its tags, every movetext skipped | 2.85 ms | 2.40 ms | -16 % |
| The same with a variation after every move | 11.01 ms | 11.01 ms | 0 % |
| Tokenizing the corpus, which skips nothing | 12.66 ms | 12.63 ms | -0.2 % |
| The corpus skipped, with a clock comment after every move | 13.64 ms | 12.95 ms | -5 % |
| A parenthesis every 8 bytes, 400,000 of them | 1.17 ms | 1.13 ms | -3 % |
| A parenthesis every 24 bytes | 3.14 ms | 1.51 ms | -52 % |
| A parenthesis every 40 bytes | 3.33 ms | 1.54 ms | -54 % |

The compiler's `-C target-cpu=native` is no such gain: the default target of macOS has NEON already.

lucena alone (`crates/edwards/benches/reading.rs`), on the Apple M5 Pro, rustc 1.99.0, its build that splits a skipped movetext into words (commit 844140f) run between two runs of the build that passes over it in one scan (commit a48f17b):

| Work | split into words | in one scan | change |
|---|---|---|---|
| The corpus read for its tags, every movetext skipped | 10.97 ms | 3.99 ms | -64 % |
| Tokenizing the corpus | 13.68 ms | 13.03 ms | -5 % |
| Replaying its main lines | 39.75 ms | 39.61 ms | -0.4 % |

The one scan leaves the reader's loop unchanged: tokenizing and replaying move with the layout of the build, by a few percent.

### Importing a PGN file

Half a million games in a fifth of a second, and the reason it is not less.

`luigi` reads a file into memory, a large one with several threads, finds where its games start in one pass of the reader, and hands them in groups to threads that copy the tags and the movetext of each (`docs/decisions/0018-luigi-cuts-games-where-the-reader-does.md`). The shortest of four runs of `crates/luigi/examples/bench_simplified.rs` on an Apple M5 Pro, commit 7a12d4c, rustc 1.101.0, in release mode, on the corpus above written 40 times over (408 MiB, 571,200 games), the file already in the system's cache:

| Threads | Time | Throughput |
|---|---|---|
| 1 | 0.775 s | 526 MiB/s |
| 4 | 0.295 s | 1,382 MiB/s |
| 8 | 0.212 s | 1,924 MiB/s |

The pass that finds the games takes about 0.16 s and runs on one thread at a time, beside the reading of the games already found, so it bounds what more threads bring.

### Reading a text with several threads

A program that reads the games with its own visitor does without that pass: `luigi::parallel_reader::read_chunks` starts each thread at a guessed game and checks the guess (`docs/decisions/0026-several-threads-read-a-text-each-game-once.md`). The shortest of four runs of `crates/luigi/examples/bench_reading.rs`, whose visitor counts the games and the moves, on the same machine, commit, compiler and file, once it is open:

| Threads | Time | Throughput |
|---|---|---|
| One reader, no thread started | 0.482 s | 847 MiB/s |
| 1 | 0.483 s | 843 MiB/s |
| 4 | 0.129 s | 3,162 MiB/s |
| 8 | 0.067 s | 6,104 MiB/s |
| 12 | 0.047 s | 8,626 MiB/s |

Opening that file takes 0.019 s. On a file of 8.6 GB, 10,355,488 games and 810,527,676 moves, in the system's cache: opened in 0.35 s, read in 8.91 s by one reader and in 0.83 s by 12 threads.

### Published perft counts

`just perft`, every published count of `lucena-conformance/tests/fixtures/` (about 17 billion leaves, counted in bulk, one thread per position): 14.9 s of tests on an AMD Ryzen 7 7840HS, commit 1266366, rustc 1.99.0.
