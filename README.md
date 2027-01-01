# lucena

Chess looks simple to program until the first pinned pawn that may not take en passant. Then come the notations, each with its dialects, and the files, with their comments left open, their old encodings and their moves written `Pe4`.

lucena takes care of that part, so that a program can start at the interesting one. It is three Rust crates under the MIT licence: the rules of standard chess, a PGN reader that copies nothing, and the import of whole files. Each is usable without the ones after it. Their answers are checked against independent references, and their speed is measured beside the libraries they can replace, defeats included.

| Crate | What it brings | Depends on |
|---|---|---|
| [`lucena`](crates/lucena/README.md) | The rules: a board as bitboards, positions valid by construction, legal moves, play and the outcome of a game; FEN, EPD, SAN and UCI read and written; PolyGlot Zobrist hashes. | nothing |
| [`edwards`](crates/edwards/README.md) | The PGN reader: tags, moves, comments, variations and results handed to a visitor, in place and without allocating; the replay of a game's moves; the main line of a game and its hash. | `lucena`; `sha2` for the hash, behind a feature |
| [`luigi`](crates/luigi/README.md) | The tools around PGN files: files opened as UTF-8 whatever their encoding, cut into games, read by several threads, imported in batches. | `edwards`, `lucena`, and four crates for encodings, memory maps and errors |

Take `lucena` to know what is legal, add `edwards` to read games, and `luigi` to swallow a file of half a million of them.

## Three moves in

Text goes in, a checked position comes out. A typing mistake, an ambiguous move or an illegal one is an error that says which it is, never a panic:

```rust
use lucena::{Position, San};

let mut position = Position::starting();
for text in ["e4", "e5", "Nf3"] {
    let chess_move = San::parse(text)?.to_move(&position)?;
    position = position.play(chess_move)?;
}
assert_eq!(position.fen().to_string(), "rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2");
```

The crates are on crates.io, released together at one version: [lucena](https://crates.io/crates/lucena), [lucena-edwards](https://crates.io/crates/lucena-edwards) and [lucena-luigi](https://crates.io/crates/lucena-luigi). The last two keep their short names in code: `use edwards::Reader`. They ask for Rust 1.101.

```toml
[dependencies]
lucena = "0.1"
lucena-edwards = { version = "0.1", features = ["line-hash"] }
lucena-luigi = "0.1"
```

## How fast it is

On an Apple M5 Pro, edwards reads every token of 14,280 real games in 12.7 milliseconds, more than a million games a second, and five million when only their tags are wanted. On an AMD Ryzen 7 7840HS, lucena counts the 4,865,609 ways to play the first five half-moves in 10 milliseconds, and says whether a position has a legal move in 5.5 nanoseconds.

A speed alone says little, so here is each task beside the other libraries, on the same machine: lucena's time as a share of theirs. Below 1, lucena is faster.

| Task | against shakmaty | against chess | against cozy-chess |
|---|---|---|---|
| Perft, starting position, depth 5 | 0.78 | 0.73 | 0.69 |
| Perft, position 2 of the Chess Programming Wiki, depth 4 | 0.66 | 0.88 | 0.84 |
| Every legal move, by a `for` loop | 0.94 | 0.98 | 1.41 |
| Every legal move, given to a function | 0.74 | 0.77 | 1.11 |
| The captures alone | 0.34 | 0.71 | 0.94 |
| The moves of one square alone | 0.08 | 0.09 | 1.19 |
| Whether there is a legal move | 0.04 | 0.08 | 1.33 |
| A move played, its legality checked | 0.70 | 0.20 | 0.91 |
| A move played, unchecked | 1.22 | 0.80 | 0.72 |
| A move written as SAN | 0.61 | no SAN writer | 0.58 |
| SAN converted to a move | 0.59 | 0.11 | 1.13 |
| UCI converted to a move | 0.50 | 0.11 | 1.11 |

Three things stand out:

- **Ask for less, pay for less.** The captures, the moves of one square or a plain yes or no each have a function of their own, which does not work out the rest. Where a library generates every move first, that is worth up to 27 times.
- **cozy-chess is the one to beat.** It is faster at handing over moves one by one, and at finding whether one exists. lucena is faster at counting moves, playing them and writing them.
- **A position that knows more costs more to make.** lucena's keeps its hash, its checkers and its pins, so shakmaty plays an unchecked move faster, and lucena wins the time back at the first question about legality.

For PGN, the other library is pgn-reader, and the machine matters as much as the code:

| Task | against pgn-reader, on an AMD Ryzen 7 7840HS | on an Apple M5 Pro |
|---|---|---|
| Reading PGN, every token | 0.97 | 0.60 |
| Replaying PGN, every move played | 0.88 | 0.85 |
| Reading the tags alone, the moves skipped | 1.19 | 0.73 |

`luigi` imports a 408 MiB file, 571,200 games as tags and movetext, in 0.86 seconds on one thread and 0.24 on eight.

The first table is the Ryzen's, the import the Apple's. The versions are shakmaty 0.30.3, chess 3.2.0, cozy-chess 0.3.4 and pgn-reader 0.29.2; the moves come from 8,192 distinct positions, but for perft and the notations. Read thin margins with care: a ratio moves by a few hundredths from one build to the next, and further from one machine to another. [docs/performance.md](docs/performance.md) has every figure and how to measure it again, and [docs/evaluation.md](docs/evaluation.md) the reason behind each.

## Which one to choose

lucena is not the answer to every chess program, and these libraries are good ones:

| | Licence | Moves and the end of a game | Notations | PGN | Variants and Chess960 |
|---|---|---|---|---|---|
| lucena, edwards, luigi | MIT | yes | FEN, EPD, SAN, UCI | read, replayed, imported | no, by design |
| [shakmaty](https://crates.io/crates/shakmaty) with [pgn-reader](https://crates.io/crates/pgn-reader) | GPL-3.0-or-later | yes | FEN, EPD, SAN, UCI | read | yes |
| [cozy-chess](https://crates.io/crates/cozy-chess) | MIT | yes | FEN, SAN, UCI | no | Chess960 |
| [chess](https://crates.io/crates/chess) | MIT | yes, repetition included | FEN, UCI, SAN read only | no | no |

- **shakmaty** for variants, Chess960, endgame tablebases (with shakmaty-syzygy) or `no_std`, and for its nine years of use, if the GPL suits your program.
- **pgn-reader**, under the GPL too, to read PGN from a stream.
- **cozy-chess** for Chess960 under MIT, or to take the legal moves one by one as fast as possible.
- **lucena** for standard chess with every notation, PGN and its import, under MIT. It writes no PGN, and is no engine.

These are the libraries lucena is measured against; crates.io has others. [docs/evaluation.md](docs/evaluation.md) compares them at length, weak points included.

## Why MIT

The rules of chess, its notations and its file format are what every chess program starts from: a database, a study tool, a server, an engine's interface. In Rust, the best established libraries for them, shakmaty and pgn-reader, are under the GPL, and a program distributed with a GPL library has to be offered under the GPL as a whole. That is a fair choice for its authors to make, and it leaves out every program that is closed, or open under another licence.

lucena is meant as a base any program can stand on, whatever its own licence. That only holds if it holds everywhere, so the licence is the same for the three crates, and:

- no published crate depends on copyleft code, which `cargo deny` checks on every change;
- shakmaty and pgn-reader are used in one place, the tests and benchmarks of `lucena-conformance`, which is never published, to compare results with. Their sources may be read to understand a difference; none of it is included here ([decision 0012](docs/decisions/0012-gpl-licensed-sources-are-read-never-included.md));
- what is taken from other projects, all of it free to use, is named in [the notices of lucena](crates/lucena/NOTICE.md).

## How it is kept right

A chess library that is almost right is wrong: one missed pin, and a stored game no longer replays. So nothing here is taken on trust.

- **Correct**: perft on every published count, about 17 billion positions; 10,000 random games compared with shakmaty at every position; 14,280 real games compared with pgn-reader; published PolyGlot hashes.
- **Robust**: no input makes a reader panic. Seeded tests give each reader tens of thousands of damaged texts on every run, and eight fuzz targets search further.
- **Fast**: a change that makes a hot path run over 5 % more instructions fails.
- **Stable**: hashes and written notations are stored by programs, so they are frozen: a released value never changes ([what a release freezes](docs/releasing.md)).

CI runs these gates on every pull request into `main` and every push to it, and fuzzes longer every week ([decision 0022](docs/decisions/0022-ci-runs-the-gates-and-counts-instructions.md)).

## Working on it

Everything runs inside the dev shell (`direnv allow`, or `nix develop`), which pins the toolchain and the cargo tools and installs the commit hooks.

```bash
just check               # the gates: formatting, Clippy, tests, doc tests, rustdoc, dependency policy
just perft               # the perft and conformance suites, optimised
just performance main    # the instructions of the hot paths, against those of a revision
just bench               # the benchmarks
just fuzz reader         # fuzz a target for ten minutes: reader, replay, main_line, import, fen, epd, san or uci
just audit               # the deterministic audit: writes audit/<date>-audit.md and .json
```

`just --list` lists them all.

```
crates/                  # the released crates: lucena, edwards, luigi
lucena-conformance/      # perft, differential tests, comparison benchmarks; never published
fuzz/                    # the fuzz targets, a workspace of their own
xtask/                   # the audit, the count of instructions, the magic numbers
docs/                    # scope, design, performance, evaluation, roadmap, releasing, audit, decisions/
audit/                   # the audit reports
.claude/                 # the rules, skills and agents for work with Claude Code
```

Start with [the scope](docs/scope.md), which says what belongs here and what does not, [the design](docs/design.md), and [the decisions](docs/decisions/), one file each. New to bitboards, pins or perft? [The glossary](docs/glossary.md) explains the words. [CLAUDE.md](CLAUDE.md) indexes the mandatory rules of `.claude/rules/`, for people as for agents. [The changelog](CHANGELOG.md) names every change of the crates' behaviour or API.

## Licence

MIT, see [LICENSE](LICENSE).
