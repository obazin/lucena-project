# lucena

Chess for Rust programs, under the MIT licence: the rules of standard chess, a streaming PGN reader, and the import of PGN files. Three crates, each usable without the ones after it, tested against independent references and measured against the libraries they can replace.

| Crate | What it brings | Depends on |
|---|---|---|
| [`lucena`](crates/lucena/README.md) | The rules: a board as bitboards, positions valid by construction, legal moves, play and the outcome of a game; FEN, EPD, SAN and UCI read and written; PolyGlot Zobrist hashes. | nothing |
| [`edwards`](crates/edwards/README.md) | The PGN reader: tags, moves, comments, variations and results handed to a visitor, in place and without allocating; the replay of a game's moves; the main line of a game and its hash. | `lucena`; `sha2` for the hash, behind a feature |
| [`luigi`](crates/luigi/README.md) | The tools around PGN files: files opened as UTF-8 whatever their encoding, cut into games, read by several threads, imported in batches. | `edwards`, `lucena`, and four crates for encodings, memory maps and errors |

A program that validates moves takes `lucena`; one that reads games adds `edwards`; one that fills a database from PGN files adds `luigi`.

## Example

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

## Performance

The time each task takes, as a share of the other library's on the same machine: below 1, lucena is faster.

| Task | against shakmaty | against chess | against cozy-chess |
|---|---|---|---|
| Perft, starting position, depth 5 | 0.78 | 0.73 | 0.69 |
| Perft, position 2 of the Chess Programming Wiki, depth 4 | 0.66 | 0.88 | 0.84 |
| Legal moves, walked by a `for` loop | 0.94 | 0.98 | 1.41 |
| Legal moves, walked by `for_each` | 0.83 | 0.87 | 1.25 |
| Legal moves, given to a function without a list | 0.74 | 0.77 | 1.11 |
| The captures alone | 0.34 | 0.71 | 0.94 |
| The moves of one square alone | 0.08 | 0.09 | 1.19 |
| Whether there is a legal move | 0.04 | 0.08 | 1.33 |
| Moves played without a check | 1.22 | 0.80 | 0.72 |
| Moves played with a legality check | 0.70 | 0.20 | 0.91 |
| Moves written as SAN | 0.61 | no SAN writer | 0.58 |
| Moves written as SAN, without `+` or `#` | 0.73 | no SAN writer | not offered |
| SAN converted to a move | 0.59 | 0.11 | 1.13 |
| UCI converted to a move | 0.50 | 0.11 | 1.11 |

| Task | against pgn-reader, on an AMD Ryzen 7 7840HS | on an Apple M5 Pro |
|---|---|---|
| Reading PGN, every token | 0.99 | 0.60 |
| Replaying PGN, every move played | 0.90 | 0.85 |
| Reading the tags alone, the moves skipped | 1.43 to 1.76 | 0.96 |

`luigi` imports a 408 MiB file, 571,200 games as tags and movetext, at 472 MiB/s on one thread and 1,724 MiB/s on eight.

lucena is mostly ahead of shakmaty and chess, by far where a part of the moves is enough, and behind cozy-chess to take the legal moves one by one, all of them or those of one square, and to ask whether there is one; [docs/evaluation.md](docs/evaluation.md) explains each result.

The first table was measured on the Ryzen, and the import on the Apple. The other libraries were shakmaty 0.30.3, chess 3.2.0, cozy-chess 0.3.4 and pgn-reader 0.29.2. lucena is measured on the code after version 0.1.0; that version has no function for a part of the moves, for the moves without a list or for SAN without its sign, takes about 1.5 times as long to play moves with a legality check and 1.3 times to write SAN, and gains nothing from `for_each`. The works on moves are timed on 8,192 distinct positions. A few margins are thin: a ratio moves by a few hundredths from one build to the next, that of the tags alone by more, and all move further from one machine to another. [docs/performance.md](docs/performance.md) has every figure and how to measure it again.

## How they compare

| | Licence | Moves and the end of a game | Notations | PGN | Variants and Chess960 |
|---|---|---|---|---|---|
| lucena, edwards, luigi | MIT | yes | FEN, EPD, SAN, UCI | read, replayed, imported | no, by design |
| [shakmaty](https://crates.io/crates/shakmaty) with [pgn-reader](https://crates.io/crates/pgn-reader) | GPL-3.0-or-later | yes | FEN, EPD, SAN, UCI | read | yes |
| [cozy-chess](https://crates.io/crates/cozy-chess) | MIT | yes | FEN, SAN, UCI | no | Chess960 |
| [chess](https://crates.io/crates/chess) | MIT | yes, repetition included | FEN, UCI, SAN read only | no | no |

Choose shakmaty for variants, Chess960, endgame tablebases (with shakmaty-syzygy) or `no_std`, and for its nine years of use, if the GPL suits your program. Choose cozy-chess for Chess960 under MIT, or when your program spends its time taking the legal moves one by one, all of them or those of one square. Choose pgn-reader, under the GPL too, to read PGN from a stream. lucena writes no PGN, and is no engine. [docs/evaluation.md](docs/evaluation.md) compares them at length, with the reasons and the weak points.

## Why MIT

The rules of chess, its notations and its file format are what every chess program starts from: a database, a study tool, a server, an engine's interface. In Rust, the complete libraries for them, shakmaty and pgn-reader, are under the GPL, and a program distributed with a GPL library has to be offered under the GPL as a whole. That is a fair choice for its authors to make, and it leaves out every program that is closed, or open under another licence. The MIT libraries cover moves, positions and part of the notations, with no PGN reader.

lucena is meant as a base any program can stand on, whatever its own licence. That only holds if it holds everywhere, so the licence is the same for the three crates, and:

- no published crate depends on copyleft code, which `cargo deny` checks on every change;
- shakmaty and pgn-reader are used in one place, the tests and benchmarks of `lucena-conformance`, which is never published, to compare results with. Their sources may be read to understand a difference; none of it is included here ([decision 0012](docs/decisions/0012-gpl-licensed-sources-are-read-never-included.md));
- what is taken from other projects, all of it free to use, is named in [the notices of lucena](crates/lucena/NOTICE.md).

## How it is kept right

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

Start with [the scope](docs/scope.md), which says what belongs here and what does not, [the design](docs/design.md), and [the decisions](docs/decisions/), one file each. [CLAUDE.md](CLAUDE.md) indexes the mandatory rules of `.claude/rules/`, for people as for agents. [The changelog](CHANGELOG.md) names every change of the crates' behaviour or API.

## Licence

MIT, see [LICENSE](LICENSE).
