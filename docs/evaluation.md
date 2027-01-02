# lucena beside the other Rust chess libraries

Two libraries list the legal moves of the same position, and one takes less time than the other. Is its code better, or did it promise less? This page compares lucena, edwards and luigi 0.1.1 with the Rust chess libraries a program could choose instead, as of 2026-12-31, and looks for the promise behind each figure, where lucena loses as where it wins.

To choose a library, find the contract your program needs in the tables, then read what each one asks for it. The speeds come from `docs/performance.md`, the releases and downloads from crates.io on 2026-12-30.

## Summary

- **lucena, edwards and luigi are the only MIT-licensed set of the table with a PGN reader**, with EPD and with the PolyGlot hash. shakmaty and pgn-reader cover more chess, under the GPL. cozy-chess and chess cover moves, positions and most notations.
- **lucena is ahead on most whole answers**: counting moves, checking and playing a move, writing SAN with its sign. Walking the moves, and on the Ryzen reading SAN and UCI, cozy-chess is faster, by 11 % on the Ryzen when lucena too gives the moves to a function without a list.
- **A part of an answer has a contract of its own**, and is far ahead of shakmaty and chess, which compute the whole or most of it. Against cozy-chess lucena takes 0.94 of the time for the captures, 1.19 times for one square's moves, and 1.33 times for whether any move exists.
- **shakmaty plays a known legal move faster**, since its position keeps less; lucena gets the time back as soon as the check, the hash or the legality is asked.
- **Reading PGN, the leader depends on the machine and the work**: edwards takes from 0.60 to 0.97 of pgn-reader's time for every token, and from 0.73 to 1.19 for the tags alone.

## Contracts

A library does not know what its callers do. It exposes contracts: a function, what it promises, and so what every caller pays. Two libraries that both "list the legal moves" may promise different things, and a ratio between them compares the promises as much as the code. So each result below is explained by three questions:

1. What does the contract promise, and what does the other library's promise in its place?
2. What does the promise cost, and to whom does it bring something?
3. Can a caller who does not need it avoid paying, through another contract?

A cost with a promise behind it is a choice. A cost no caller can avoid, for something many do not need, is a missing contract, and a weak point.

## The field

| Crate | Licence | Latest release | Downloads, last 90 days | What it covers |
|---|---|---|---|---|
| shakmaty | GPL-3.0-or-later | 0.31.0, December 2026, first released 2017 | 226k | Standard chess, Chess960 and variants; FEN, EPD, SAN, UCI, Zobrist |
| pgn-reader | GPL-3.0-or-later | 0.30.0, December 2026, first released 2017 | 41k | A streaming PGN reader, on shakmaty |
| cozy-chess | MIT | 0.3.4, April 2024, first released 2021 | 104k | Standard chess and Chess960; FEN, SAN, UCI, a Zobrist hash, checkmate, stalemate and the 50-move rule |
| chess | MIT | 3.2.0, March 2021, first released 2016 | 24k | Standard chess, a Zobrist hash, the state of a game with repetition; FEN, UCI, SAN read and not written |
| pleco | MIT | 0.5.0, April 2019, first released 2017 | 3k | Move generation and an engine; not measured here |
| lucena, edwards, luigi | MIT | 0.1.1, December 2026 | just published | Standard chess; FEN, EPD, SAN, UCI, the PolyGlot Zobrist hash; PGN read and replayed; PGN files imported on several threads |

## What each library promises

Read in the sources of the versions measured: shakmaty 0.30.3, pgn-reader 0.29.2, chess 3.2.0, cozy-chess 0.3.4.

| Contract | lucena | shakmaty | chess | cozy-chess |
|---|---|---|---|---|
| A position keeps, beside the board and the rights | hash, checkers, pins, both clocks | both clocks | hash, checkers, pins; no clock | hash, checkers, pins, both clocks |
| A move holds | origin, destination, role, captured role, promotion, whether it castles or takes en passant | the same | origin, destination, promotion | origin, destination, promotion |
| The legal moves come as | a list of destination sets, each move built when walked; one square's, as its set alone; or each move given to a function of the caller, which may stop | a list of moves already built | an iterator over destination sets | destination sets given to a function of the caller |
| Moves of chosen pieces only | yes, any set of squares | those of a role to one square; castlings; promotions; en passant | no | yes |
| Moves to chosen squares only | yes, any set of squares | those of a role to one square | yes, by a mask on the iterator | by the caller, on each set |
| The captures, en passant included | yes | yes | by a mask, en passant aside | by the caller, on each set |
| Whether a legal move exists, answered at the first | yes | no | no | yes |
| Whether a move is legal | judged alone | looked for among the moves of its role to its square | looked for among all the moves | judged alone |
| SAN written | with or without its sign | with or without | no | always with its sign |
| The hash | PolyGlot's, read | PolyGlot's among others, computed when asked, or updated by the caller | its own, read | its own, read |

shakmaty also has a function for the captures; for standard chess it generates every move and keeps some, so it saves the caller a filter and no time.

## The figures

lucena's time over each library's, on an AMD Ryzen 7 7840HS: below 1, lucena is faster. The works on moves run on 8,192 distinct positions of random games, but for perft and the notations, on the Chess Programming Wiki's positions.

| Work | over shakmaty's | over chess's | over cozy-chess's |
|---|---|---|---|
| Perft, starting position, depth 5 | 0.78 | 0.73 | 0.69 |
| Perft, position 2, depth 4 | 0.66 | 0.88 | 0.84 |
| Legal moves, walked by a `for` loop | 0.94 | 0.98 | 1.41 |
| Legal moves, walked by `for_each` | 0.83 | 0.87 | 1.25 |
| Legal moves, given to a function without a list | 0.74 | 0.77 | 1.11 |
| The captures | 0.34 | 0.71 | 0.94 |
| The moves of one square | 0.08 | 0.09 | 1.19 |
| Whether there is a legal move | 0.04 | 0.08 | 1.33 |
| A legal move played unchecked | 1.22 | 0.80 | 0.72 |
| A legal move played after a check | 0.70 | 0.20 | 0.91 |
| A move played, and the new position hashed | 0.90 | another hash | another hash |
| A move written as SAN | 0.61 | not offered | 0.58 |
| A move written as SAN without its sign | 0.73 | not offered | not offered |
| SAN converted to the move | 0.59 | 0.11 | 1.13 |
| UCI converted to the move | 0.50 | 0.11 | 1.11 |

| Work | over pgn-reader's, on the Ryzen | on an Apple M5 Pro |
|---|---|---|
| PGN read, every token | 0.97 | 0.60 |
| PGN replayed, every move of the main lines played | 0.88 | 0.85 |
| PGN read for its tags, the movetexts skipped | 1.19 | 0.73 |

## Why

### Counting the moves: ahead of all three

A `MoveList` holds, for each piece, the set of squares it may go to, and builds a move only when it is walked (`docs/decisions/0007-the-move-list-holds-destination-sets.md`). Its length is a sum of popcounts, so a caller who counts builds no move, and the last level of a perft is a count. shakmaty promises a list of built moves and builds them all to count them. chess and cozy-chess hold sets too and count the same way; the unpinned pawns, which lucena moves together as shifted sets where the others take them one by one, are a choice that sets it apart, whose share of the gain is not measured.

### Walking the moves: behind cozy-chess

lucena's move says what it captures and whether it castles or takes en passant; cozy-chess's holds two squares and a promotion, and leaves the rest to be asked of the board. The promise serves a caller who sorts, writes or shows moves, and it is cheap: taken out, it saves 4 % of a walk. It stays in the one `Move` there is, since a second type of move would give every function that takes one two forms, for 4 %.

It is not most of the gap. The list is more than half of what separates `for_each` from cozy-chess: it owns its moves, with the board they are played on, 440 bytes, so it outlives the call, can be counted, walked again and searched, where cozy-chess hands its sets over one by one and keeps none. A caller who wants none of this has a contract without it, `try_for_each_legal_move`, which gives each move to a function as it is found and stops when the function asks. On the Ryzen it takes 119 ns a position, where the list walked by `for_each` takes 134 and cozy-chess 107; on the Apple 75, 82 and 73.

A `for` loop costs more again, 151 ns on the Ryzen and 93 on the Apple: it asks for one move at a time, so the walk keeps its place between two moves, where `for_each` promises to take them all and loops over each set. That is why the same list has two figures.

What is left between lucena without a list and cozy-chess, 1.11 on the Ryzen and 1.03 on the Apple, holds the captured role; the rest was not taken apart. On the six positions of the wiki, repeated until the processor foresees them, it is 1.22 and 1.62 (`docs/performance.md`).

### A part of the moves: a contract each, ahead of the libraries that compute the whole

A caller who wants one square's moves, the captures or a yes or no asks for that, and pays for no other move (`docs/decisions/0024-the-api-exposes-contracts-and-presumes-no-use.md`): 0.12, 0.49 and 0.11 of the time of cutting them from the whole (`docs/performance.md`). shakmaty and chess generate every piece's moves first, but for shakmaty's moves of one role to one square, hence their ratios.

cozy-chess has the same contracts but two. It leaves the captures to its caller, who cuts each set by the opponent's squares and looks for en passant apart; `legal_captures` gives them whole, and is a little the faster on the Ryzen, a little the slower on the Apple. And it hands the sets of several pieces over one by one, where `legal_moves_within` promises a list the caller keeps, counts and walks again.

For one square lucena has both contracts. `legal_moves_from` gives the set of destinations, as cozy-chess does, and borrows the position; `legal_moves_within` gives a list that stands without it, 440 bytes for a single entry, and takes about twice the time. What is left between `legal_moves_from` and cozy-chess, 1.19 on the Ryzen and 1.36 on the Apple, was taken apart on the Apple: of 3 ns, 2 are the captured role each move holds, and 1 is in finding the destinations.

`has_legal_move` and cozy-chess both stop at the first piece that has a move. What separates them, 5.5 ns against 4.1, was not looked for.

### Playing a move: behind shakmaty unchecked, ahead when anything is asked after

A lucena position promises its hash, its checkers and its pins, and so do chess's and cozy-chess's. `play_unchecked` pays for them: 38 % of its time for the checkers and the pins, 9 % for the hash. shakmaty's position keeps none of the three and plays a move faster.

The cost comes back at the first question. Judging a move needs the checkers and the pins: lucena reads them and judges the move alone, so a move checked and played takes 0.70 of shakmaty's time. Hashing the new position takes a read, so a move played and hashed takes 0.90. A caller who asks nothing of a position but its board pays for all three and cannot avoid it. That stays a choice: a position without them would be a second type, or one whose cost moves to each question.

chess keeps the same as lucena and promises the same legality, but looks for the move among all those it generates, hence 0.20.

### Writing SAN: ahead, with the sign and without

The PGN standard's form ends with `+` or `#`, so writing it takes playing the move and, on a check, looking for a reply. lucena, shakmaty and cozy-chess pay for this, and lucena is the fastest of the three. A caller who does not want the sign, or who holds the position after the move, asks for the SAN without it, and for the sign apart: lucena then takes 0.61 of its own time and 0.73 of that of shakmaty, the only other one to offer it.

### Reading SAN and UCI: ahead of shakmaty and chess, not of cozy-chess on every machine

cozy-chess goes from the text to the move in one function. lucena reads the text into a `San` or a `Uci` that stands without a position, then converts it, and promises more on the way: an error that names the fault of the text, one that tells an ambiguous move from an illegal one, and, for SAN, a refusal when the `x` disagrees with the board, which cozy-chess ignores. The move it returns holds its captured role. On the Ryzen this takes 1.13 times cozy-chess's time for SAN and 1.11 times for UCI; on the Apple 0.83 to 0.87 and 0.90 to 0.99. What each promise costs is not measured.

chess looks for the move among all the legal ones, for SAN and for UCI, hence 0.11 for both.

### Reading PGN: ahead on tokens, behind on tags alone on one machine

edwards reads a slice of bytes in place and hands out slices of it; pgn-reader reads any `Read` through a buffer of its own, so it takes a file larger than memory or a compressed stream without a memory map. Each gives its visitor every move already read as SAN, so a visitor that only copies the text pays for the reading in both; edwards gives the bytes beside it. What that costs is not measured.

For the tags alone, the two promise different ends. pgn-reader ends a skipped game at the first empty line, or line starting with `[`, outside a comment, which it finds by jumping from one line feed to the next. edwards promises that a game skipped ends where it ends when read, so it looks at every byte, sixteen at a time; two of the corpus's 14,280 games hold an empty line before their result, and pgn-reader gives each as two games. The promise is what lets a caller skip and read the same file and count the same games. Its price depends on the processor: 0.73 of pgn-reader's time on the Apple, 1.19 on the Ryzen, where more than half of the time goes to the tags themselves.

## What a caller of lucena cannot avoid paying

| Paid for | Share | Another contract without it |
|---|---|---|
| The checkers and the pins, when a move is played | 38 % | none, by choice: every question of legality reads them |
| The hash, when a move is played | 9 % | none, by choice: kept, it is a read |
| The captured role, when moves are walked | 4 % | none, by choice: it would take a second type of move |
| SAN read from a PGN the caller only copies | not measured | none |

The shares are measured on an Apple M5 Pro (`docs/performance.md`).

## Beyond speed

- **Licence.** GPL-3.0 rules shakmaty and pgn-reader out for a program distributed closed or under a permissive licence. lucena, chess and cozy-chess are MIT, and lucena depends on nothing copyleft (`docs/decisions/0001-scope-and-licence.md`).
- **Evidence of correctness.** Perft on every published count, about 17 billion leaves. 10,000 random games compared with shakmaty at every position, on the moves, check, the outcome, FEN, EPD, SAN, UCI and the hash; a corpus of 14,280 real games compared with pgn-reader. Seeded robustness tests of every reader on every `just check`, eight fuzz targets, and CI on Linux, macOS and Windows, which fails on a hot path that runs over 5 % more instructions.
- **Engineering.** No `unsafe` in lucena, none in edwards but behind its feature `neon`, off by default, and one block in luigi, to map a file; no allocation on the hot paths; tables built at compile time, with no build script; no CPU-specific code but that feature's.
- **Strictness and leniency.** A strict reader beside a lenient one for FEN, EPD and SAN, errors that name the fault, and in edwards the reading of moves and `FEN` tags as stored games write them.
- **Import.** luigi reads a 408 MiB file into tags and movetexts at 472 MiB/s on one thread and 1,724 MiB/s on eight, on an Apple M5 Pro. The other libraries measured here have no counterpart.

## Where lucena is behind, speed aside

- **Maturity.** shakmaty has nine years of use and 635,000 downloads. Few programs use lucena, and real input finds the bugs that tests do not.
- **Standard chess only, by choice.** Chess960 and variants are out for good (`docs/decisions/0001-scope-and-licence.md`).
- **Missing capabilities.** Repetition over a game, which chess has, and PolyGlot books (`docs/roadmap.md`); PGN writing, tablebases and engines are out of scope (`docs/scope.md`).
- **No `no_std`, no `serde`.** shakmaty has both, and cozy-chess the first.
- **A recent Rust.** The crates ask for Rust 1.101, the toolchain they are tested on.

## Which library for which contract

| What the program needs | Choose |
|---|---|
| Variants, Chess960 with PGN, endgame tablebases, and the GPL suits it | shakmaty and pgn-reader |
| Chess960 under MIT; the moves of chosen pieces, or a walk of all of them, as fast as possible | cozy-chess |
| Standard chess with every notation, the PolyGlot hash, PGN or its import, under MIT | lucena, edwards, luigi |
| PGN from a stream, or its tags alone on a processor like the Ryzen measured, and the GPL suits it | pgn-reader |
| Repetition over a game under MIT | chess, with no release since 2021 |

## Limits of this comparison

- crates.io holds other chess crates, some of them MIT-licensed and with a PGN reader, such as gigachess and bragd-gamefiles. None was measured, so nothing here ranks lucena among all of them.
- shakmaty and pgn-reader have each had a release since the versions measured.
- A ratio moves by a few hundredths from one build to the next, and more from one machine to another; two processors were tried.
- The positions come from random games, whose moves are not those of players; the games are 14,280 of FIDE events, with two comments and no variation.
- The reasons above are of two kinds: a share given as a figure was measured; the rest is read from the sources, and says so where a doubt remains.

## What comes next

1. The search for the end of a comment, one byte at a time, whether the comment is read or skipped.
2. What reading each SAN costs a PGN visitor that does not use it.
3. The same measures against shakmaty 0.31 and pgn-reader 0.30.
4. Repetition, then PolyGlot books (`docs/roadmap.md`).
