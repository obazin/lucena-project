# lucena beside the other Rust chess libraries

What this page is: an evaluation of lucena against the Rust chess libraries a program could choose instead, as of 2026-12-21, at commit 328eaad (milestone 4 done). Why it exists: to say where lucena stands, what it lacks and what to do next. How to use it: as a snapshot to compare with when the milestones it names are done; the figures come from `lucena/docs/performance.md` and crates.io on that date.

## Summary

lucena is already the best-tested and fastest MIT option measured for standard chess rules, but not yet a library anyone can depend on: unreleased, without hashing or PGN, and not yet measured against cozy-chess, its most likely MIT rival.

## The field

| Crate | Licence | Latest release | Downloads, last 90 days | What it covers |
|---|---|---|---|---|
| shakmaty | GPL-3.0-or-later | 0.30.3, November 2026, first released 2017 | 189k | Standard chess, Chess960 and variants; FEN, SAN, UCI, Zobrist; PGN through pgn-reader, also GPL-3.0 |
| chess | MIT | 3.2.0, March 2021 | 23k | Standard chess move generation and Zobrist; no SAN writer; apparently unmaintained |
| cozy-chess | MIT | 0.3.4, April 2024 | 85k | Standard chess and Chess960 move generation, built for speed |
| pleco | MIT | 0.5.0, April 2019 | 3k | Move generation and an engine; apparently abandoned |
| lucena | MIT | unreleased | none | Standard chess only: FEN, EPD, SAN, UCI; hashing and PGN to come |

## Where lucena is ahead

- **Licence and completeness together.** shakmaty is the complete library, but GPL-3.0 rules it out for closed or permissively licensed programs; the MIT crates are move generators. Once milestones 5 and 6 land, lucena is the only MIT crate with rules, every notation, hashing and a PGN reader.
- **Evidence of correctness.** Perft on every published count (about 17 billion leaves); 10,000 random games compared with shakmaty at every position on the moves, check, the outcome, FEN in both directions, SAN and UCI; a brute-force check of 1.14 billion SAN conversions; 314 tests, 98.6 % line coverage, an audit at 100 (`audit/2026-12-21-audit.md`).
- **Speed against shakmaty**, same machine (`lucena/docs/performance.md`):

| Work | lucena's time as a share of shakmaty's |
|---|---|
| Perft, starting position, depth 5 | 0.80 |
| Perft, position 2, depth 4 | 0.68 |
| Every legal move played with a legality check | 0.78 |
| Every legal move written as SAN | 0.73 |
| SAN converted to the move | 0.67 |

  lucena is also faster than chess on every comparison run, about 8 times on SAN to move.
- **Engineering.** No `unsafe`; no allocation on the hot paths; tables built at compile time by `const fn`, with no build script (chess generates its tables in one); no CPU-specific feature, so the speed holds on every build.
- **Strictness to the standards.** FEN's en passant square as the PGN standard writes it (`lucena/docs/decisions/0002-fen-and-epd-follow-the-pgn-standard.md`); a strict SAN reader beside a lenient one (`lucena/docs/decisions/0008-san-is-read-strictly-or-leniently.md`); errors that name the fault, where chess refuses valid SAN such as `dxc8=Q`.

## Where lucena is behind

- **Maturity and adoption.** shakmaty has nine years of real-world use and about 590,000 downloads; lucena has no release and no user. Real input finds the bugs that tests do not.
- **Missing capabilities.** Zobrist hashing (milestone 5), PGN reading (milestone 6), repetition and opening books (after the first release). shakmaty and pgn-reader do all of them today.
- **Standard chess only, by design.** A program that needs Chess960 or variants must choose shakmaty, or cozy-chess for Chess960; `lucena/docs/decisions/0001-scope-and-licence.md` keeps both out for good.
- **Thin margins in places.** Legal moves at 0.93 of shakmaty's time, UCI to move at 0.98, perft of position 2 at 0.91 of chess's; the ratios move by a few hundredths from one build to the next, so the lead is fragile there.
- **No `no_std`.** lucena does not declare it; shakmaty's documentation shows an `alloc` feature, which suggests it runs without the standard library.
- **No engine-oriented features.** Copy-make only: no make and unmake, no pseudo-legal generation, no pawn hash. That fits lucena's scope, but engine authors look for them.

## The blind spot: cozy-chess

The comparison bench runs lucena against shakmaty and chess, not against cozy-chess, the fast and maintained MIT move generator. For a program that needs only fast move generation under MIT, it is lucena's direct rival, and no figure says how lucena compares. Its MIT licence also allows reading its code, with an entry in `lucena/NOTICE.md` for any idea taken.

## What to do next

1. Add cozy-chess to the comparison bench (perft, legal moves, checked play) before claiming to lead on speed: a dev-dependency of the conformance crate and a few bench functions.
2. Finish milestones 5 and 6: hashing and PGN turn lucena from a fast move generator with notation into the complete MIT alternative to shakmaty.
3. Release 0.1.0 soon after (milestone 7), so lucena meets real input.
4. Fuzz the FEN, SAN and UCI readers too, not only the PGN tokenizer milestone 6 plans: they face untrusted input as well.
