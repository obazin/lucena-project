# lucena beside the other Rust chess libraries

What this page is: an evaluation of lucena, with edwards and luigi, against the Rust chess libraries a program could choose instead, as of 2026-12-30, for version 0.1.0. Why it exists: to say where lucena stands, what it lacks and what to do next. How to use it: as a snapshot to compare with at a later release; the speeds come from `docs/performance.md`, the coverage from `audit/2026-12-30-audit.md`, the releases and downloads from crates.io on that date.

## Summary

lucena is a complete MIT-licensed set for standard chess: rules, every usual notation, hashing, PGN reading and the import of PGN files. It is faster than shakmaty, pgn-reader and chess, narrowly on some paths. Against cozy-chess, its closest MIT rival for move generation, it is faster on perft, and takes about 1.8 times as long to walk the legal moves and to play them checked. It has had few users so far.

## The field

| Crate | Licence | Latest release | Downloads, last 90 days | What it covers |
|---|---|---|---|---|
| shakmaty | GPL-3.0-or-later | 0.31.0, December 2026, first released 2017 | 226k | Standard chess, Chess960 and variants; FEN, SAN, UCI, Zobrist |
| pgn-reader | GPL-3.0-or-later | 0.30.0, December 2026, first released 2017 | 41k | A streaming PGN reader, on shakmaty |
| cozy-chess | MIT | 0.3.4, April 2024, first released 2021 | 104k | Standard chess and Chess960 move generation, built for speed; FEN, UCI, a Zobrist hash, checkmate, stalemate and the 50-move rule |
| chess | MIT | 3.2.0, March 2021, first released 2016 | 24k | Standard chess move generation, Zobrist, the state of a game with repetition; SAN read, not written; no release since 2021 |
| pleco | MIT | 0.5.0, April 2019, first released 2017 | 3k | Move generation and an engine; no release since 2019 |
| lucena, edwards, luigi | MIT | 0.1.0, December 2026 | just published | Standard chess: rules, FEN, EPD, SAN, UCI, PolyGlot Zobrist; PGN reading and replay; PGN files imported on several threads |

## Where lucena is ahead

- **Licence and completeness together.** shakmaty and pgn-reader cover more chess, but GPL-3.0 rules them out for closed or permissively licensed programs, and the other MIT crates of the table cover moves and positions, without a SAN writer or a PGN reader. lucena is the only one of them under MIT with every notation, hashing and a PGN reader.
- **Speed against shakmaty, pgn-reader and chess**, each on one machine (`docs/performance.md`), measured against shakmaty 0.30.3, pgn-reader 0.29.2 and chess 3.2.0:

| Work | lucena's time over shakmaty's or pgn-reader's | over chess's |
|---|---|---|
| Perft, starting position, depth 5 | 0.80 | 0.75 |
| Perft, position 2, depth 4 | 0.67 | 0.91 |
| Legal moves, every move walked | 0.92 | 0.99 |
| Every legal move played with a legality check | 0.91 | 0.28 |
| Every legal move played and the new position hashed | 0.90 | not compared |
| Every legal move written as SAN | 0.81 | no SAN writer |
| SAN converted to the move | 0.61 | 0.11 |
| UCI converted to the move | 0.67 | 0.15 |
| PGN read, every token | 0.60 | no PGN reader |
| PGN replayed, every move of the main lines played | 0.85 | no PGN reader |
| PGN read for its tags, the movetexts skipped | 0.96 | no PGN reader |

- **Import on several threads.** luigi reads a 408 MiB file into tags and movetexts at 472 MiB/s on one thread and 1,724 MiB/s on eight.
- **Evidence of correctness.** Perft on every published count, about 17 billion leaves. 10,000 random games compared with shakmaty at every position, on the moves, check, the outcome, FEN, EPD, SAN, UCI and the hash; a corpus of 14,280 real games compared with pgn-reader. Seeded robustness tests of every reader on every `just check`, and eight fuzz targets over FEN, EPD, SAN, UCI, PGN, the main line and the import. 644 tests, doc tests included (`just test`), 98.6 % line coverage and an audit at 99.4 of 100 (`audit/2026-12-30-audit.md`). CI runs the gates on Linux, macOS and Windows, and fails on a hot path that runs over 5 % more instructions.
- **Engineering.** No `unsafe` in lucena or edwards, and one block in luigi, to map a file; no allocation on the hot paths; tables built at compile time by `const fn`, with no build script; no CPU-specific feature, so the speed holds on every build.
- **Strictness to the standards, and leniency where files need it.** A strict reader beside a lenient one for FEN, EPD and SAN, errors that name the fault, and in edwards the reading of moves and `FEN` tags as stored games write them.

## Where lucena is behind

- **Legal moves and checked play against cozy-chess.** lucena takes 1.83 and 1.81 times its time (below).
- **Maturity and adoption.** shakmaty has nine years of use and 635,000 downloads. Few programs use lucena, and real input finds the bugs that tests do not.
- **Standard chess only, by design.** A program that needs Chess960 or variants must choose shakmaty, or cozy-chess for Chess960; `docs/decisions/0001-scope-and-licence.md` keeps both out for good.
- **Missing capabilities.** Repetition over a game and PolyGlot books (`docs/roadmap.md`); PGN writing, tablebases and engine features are out of scope (`docs/scope.md`).
- **Thin margins in places.** Legal moves take 0.92 of shakmaty's time and as long as chess's, checked play 0.91 of shakmaty's, and tags alone 0.96 of pgn-reader's; on the AMD Ryzen 7 7840HS, reading and replaying PGN take 0.93 and 0.92 of pgn-reader's. The ratios move by a few hundredths from one build to the next, and shakmaty and pgn-reader have each had a release since they were measured.
- **No `no_std`, no `serde`.** shakmaty has features for both.
- **A recent Rust.** The crates ask for Rust 1.101, the toolchain they are tested on.

## Beside cozy-chess

For a program that needs only fast move generation under MIT, cozy-chess is lucena's direct rival. The two are measured on the four works they share, cozy-chess 0.3.4 with its default features, on an AMD Ryzen 7 7840HS (`docs/performance.md`):

| Work | lucena | cozy-chess | lucena's time over cozy-chess's |
|---|---|---|---|
| Perft, starting position, depth 5 | 10.29 ms | 14.48 ms | 0.71 |
| Perft, position 2, depth 4 | 7.67 ms | 8.94 ms | 0.86 |
| Legal moves, every move walked | 483 ns | 264 ns | 1.83 |
| Every legal move played with a legality check | 4.57 µs | 2.53 µs | 1.81 |

Neither leads on every work. lucena is ahead on perft, which counts its last level without walking the moves; cozy-chess is well ahead where each move is taken one by one, or checked before it is played. Built for x86-64-v3, both are faster on perft and the picture is the same. cozy-chess has no SAN; UCI, whose castling it writes as the king taking its rook, and hashing are not compared. Its MIT licence allows reading its code, with an entry in `crates/lucena/NOTICE.md` for any idea taken.

## What to do next

1. Decide whether to work on the walk of the legal moves and on checked play, where cozy-chess is ahead; lucena does not claim to lead on speed among the MIT crates.
2. Measure again against shakmaty 0.31 and pgn-reader 0.30.
3. Compare the API with 0.1.0 by a semver check before the next release.
4. Repetition, then PolyGlot books (`docs/roadmap.md`).
