# Lucena

**Chess foundations for Rust. Built with care, released with freedom.**

A complete, fast and reliable foundation for standard chess in Rust. MIT-licensed, carefully engineered, and ready to build upon.

Lucena provides the building blocks of chess: positions, legal moves, notations, hashing and PGN reading. Whether you're building an engine, a chess database, an analysis tool or a commercial application, Lucena takes care of the chess fundamentals so you can focus on what makes your project yours.

## Why Lucena?

I started Lucena while building my own commercial chess application.

I wanted a solid chess foundation in Rust, but I also wanted the freedom to distribute my application under a licence of my choice. The licensing terms of some existing solutions, particularly GPL-licensed libraries, made that difficult.

I didn't want to compromise on completeness or reliability just to have that freedom.

The Rust chess ecosystem already had excellent work to learn from. In particular, [Shakmaty](https://crates.io/crates/shakmaty) was a tremendous source of inspiration. Its elegant design and thoughtful implementation showed me what a well-engineered chess library could look like. I learned a lot from studying its approach.

Lucena grew out of that experience: a practical need, a lot of learning, and a desire to explore another approach.

But there is another reason why I wanted to build it.

**Open source has given me a lot over the years. Lucena is also my way of giving something back.**

I hope it will be useful to other developers who share a passion for chess and enjoy building things with Rust — whether they're creating an engine, a chess database, a study tool, an online platform or simply experimenting with an idea.

My goal is to provide a foundation that is:

- **Free to build upon.** All three crates are MIT-licensed, with no copyleft dependencies in the published crates.
- **Reliable by design.** Chess rules, positions and notations are checked against independent implementations and established reference data.
- **Fast and measurable.** Performance matters, so it is benchmarked and protected against regressions.
- **Focused.** Lucena implements standard chess and the tools around it. It doesn't try to be an engine or dictate how you should build your application.

Lucena is an independent project, built with respect for the work that came before it and appreciation for the community that makes projects like this possible.

I hope you enjoy building with it as much as I enjoy building it.

## Why the name Lucena?

Lucena takes its name from **Luis Ramírez de Lucena**, an important figure in the early history of European chess.

His *Repetición de amores y arte de ajedrez*, printed in Salamanca around 1497, is the oldest surviving printed book on chess. Lucena's work helped shape the way chess knowledge was studied, documented and passed on to future generations.

The name reflects an idea that is central to this project: **bringing together chess tradition and modern technology.**

My approach to chess software development is to express the concepts of chess at the algorithmic level — turning the rules, structures and ideas of the game into clear, reliable and efficient building blocks.

In that sense, Lucena is a bridge between two worlds: the centuries-old intellectual heritage of chess and the possibilities of modern software engineering.

> A name rooted in chess history, for building the chess software of tomorrow.

## What you get

Lucena is organised into three crates. Each builds on the previous one, so you can choose the level of functionality your application needs.

| Crate | What it provides | Depends on |
|---|---|---|
| [`lucena`](crates/lucena/README.md) | Chess rules, bitboards, positions, legal moves, game outcomes, FEN, EPD, SAN, UCI and PolyGlot Zobrist hashing. | Nothing |
| [`edwards`](crates/edwards/README.md) | Streaming PGN reading, tags, moves, comments, variations, game replay and main-line hashing. | `lucena` |
| [`luigi`](crates/luigi/README.md) | PGN file handling, game extraction, multi-threaded reading and batch import. | `edwards`, `lucena` |

A program that validates moves needs only `lucena`. Add `edwards` to read and replay games. Add `luigi` when you need to process larger PGN collections.

The crates are published on crates.io and released together under the same version:

- [lucena](https://crates.io/crates/lucena)
- [lucena-edwards](https://crates.io/crates/lucena-edwards)
- [lucena-luigi](https://crates.io/crates/lucena-luigi)

The last two retain their shorter names in Rust code: `edwards` and `luigi`.

Lucena requires Rust 1.101 or later.

## Getting started

Add the crates you need to your `Cargo.toml`:

```toml
[dependencies]
lucena = "0.1"
lucena-edwards = "0.1"
lucena-luigi = "0.1"
```

Enable optional features when needed:

```toml
[dependencies]
lucena-edwards = { version = "0.1", features = ["line-hash"] }
```

### A small example

Parsing and playing moves in SAN is straightforward:

```rust
use lucena::{Position, San};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut position = Position::starting();

    for text in ["e4", "e5", "Nf3"] {
        let chess_move = San::parse(text)?.to_move(&position)?;
        position = position.play(chess_move)?;
    }

    println!("{}", position.fen());

    Ok(())
}
```

The resulting position is:

```text
rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2
```

## Performance

Performance is an engineering concern, not a marketing claim. Lucena is benchmarked against established Rust chess libraries, using the same workloads on the same machines.

The figures below express the time taken by Lucena as a ratio of the comparison library's time. **A value below 1.0 means Lucena was faster for that particular workload.**

### Chess rules and notation

| Workload | vs. Shakmaty | vs. chess |
|---|---:|---:|
| Perft, starting position, depth 5 | 0.78 | 0.73 |
| Perft, Chess Programming Wiki position 2, depth 4 | 0.66 | 0.88 |
| Legal moves | 0.94 | 0.98 |
| Moves played with a legality check | 0.70 | 0.20 |
| Moves written as SAN | 0.61 | — |
| SAN converted to a move | 0.59 | 0.11 |
| UCI converted to a move | 0.50 | 0.11 |

### PGN processing

| Workload | vs. pgn-reader, Apple M5 Pro | vs. pgn-reader, AMD Ryzen 7 7840HS |
|---|---:|---:|
| Reading PGN, every token | 0.60 (804 MiB/s) | 0.97 (649 MiB/s) |
| Replaying PGN, every move played | 0.85 (271 MiB/s) | 0.88 (191 MiB/s) |
| Reading tags only, skipping movetext | 0.73 (3.54 GiB/s) | 1.19 (2.76 GiB/s) |

The speeds in brackets are Lucena's. Reading tags only, Lucena leads on the Apple and pgn-reader on the Ryzen.

On the Apple M5 Pro, `luigi` imports a 408 MiB file containing 571,200 games at:

- **526 MiB/s** on one thread.
- **1,924 MiB/s** on eight threads.

These are measured results, not universal guarantees. The chess benchmarks were measured on an AMD Ryzen 7 7840HS, and the PGN ones on both machines. Comparison versions were Shakmaty 0.30.3, chess 3.2.0 and pgn-reader 0.29.2.

Some performance differences are narrow, and ratios can move slightly between builds.

See [Performance](docs/performance.md) for the complete measurements, methodology and instructions to reproduce them.

## How does Lucena compare?

There are several good chess libraries in the Rust ecosystem. They address different needs, and choosing between them depends on what you're building.

| Library | Licence | Chess rules | Notations | PGN | Variants / Chess960 |
|---|---|---|---|---|---|
| **Lucena + Edwards + Luigi** | MIT | Yes | FEN, EPD, SAN, UCI | Read, replay, import | No |
| [Shakmaty](https://crates.io/crates/shakmaty) + [pgn-reader](https://crates.io/crates/pgn-reader) | GPL-3.0-or-later | Yes | FEN, EPD, SAN, UCI | Read | Yes |
| [cozy-chess](https://crates.io/crates/cozy-chess) | MIT | Yes | FEN, SAN, UCI | No | Chess960 |
| [chess](https://crates.io/crates/chess) | MIT | Yes | FEN, UCI, SAN (read only) | No | No |

- **Choose Shakmaty** if you need variants, Chess960, endgame tablebases through shakmaty-syzygy, or `no_std` support. It also has a long history of real-world use and a mature ecosystem.
- **Choose cozy-chess** if fast move generation is your primary concern.
- **Choose Lucena** if you want a complete set of standard chess foundations, including notation, hashing and PGN processing, under the MIT licence.

There are trade-offs, and Lucena has limitations too. It does not write PGN, does not implement Chess960 or variants, and is not a chess engine. It is also slower than cozy-chess at handing over legal moves one by one.

For a more detailed comparison, including limitations and evaluation criteria, see [Evaluation](docs/evaluation.md).

## Built to be trusted

Chess is a game of precise rules. A subtle mistake in move generation, notation or hashing can have consequences far beyond the immediate position.

Correctness and robustness are therefore treated as first-class engineering requirements.

Lucena uses several complementary approaches to validate its implementation:

- **Move generation:** perft tests against published reference counts, covering approximately 17 billion positions.
- **Independent comparison:** 10,000 random games compared position by position against Shakmaty.
- **PGN conformance:** 14,280 real games compared against pgn-reader.
- **Hashing:** PolyGlot Zobrist hashes checked against published reference positions.
- **Robustness:** seeded tests exercise readers with tens of thousands of damaged inputs on every run, complemented by eight fuzz targets.
- **Performance regression checks:** changes that increase instruction counts on critical paths by more than 5% fail the corresponding checks.
- **Stable output:** hashes and written notations are frozen once released, protecting applications that store and rely on them.

Continuous integration runs these checks on every pull request into `main`, and on any commit pushed to it that has not passed them yet. Longer fuzzing runs are performed weekly.

See [Design](docs/design.md), [Scope](docs/scope.md) and [Audit](docs/audit.md) for more details.

## Design principles and scope

Lucena deliberately focuses on standard chess.

It aims to provide a dependable implementation of the game and its surrounding formats, without taking responsibility for the applications built on top of it.

A few principles guide its design:

- **Small foundations:** the core `lucena` crate has no dependencies.
- **Explicit scope:** standard chess only, without variants or Chess960.
- **Validated positions:** positions created from external setups are checked against chess-specific consistency rules.
- **Efficient representation:** bitboards and magic bitboards provide efficient board and attack operations.
- **Predictable behaviour:** notation, hashing and other externally observable values are carefully defined and tested.
- **Optional capabilities:** features that are not part of the fundamental rules of chess can remain optional.

The core also provides an optional `strategy` feature for additional board-oriented strategic helpers.

The intention is to give developers useful chess concepts at the algorithmic level, while leaving architectural and application-level decisions entirely in their hands.

See [Scope](docs/scope.md) and [Design](docs/design.md) for the complete specification.

## Working on Lucena

Contributions, feedback and thoughtful discussions are welcome.

The development environment uses Nix and direnv to keep the toolchain and development tools consistent.

After setting up the environment (`direnv allow` or `nix develop`), the following commands are available:

```bash
just check               # Formatting, Clippy, tests, docs and dependency policy
just perft               # Perft and conformance suites
just performance main    # Performance regression checks
just bench               # Benchmarks
just fuzz reader         # Fuzz a reader for ten minutes
just audit               # Generate a deterministic audit report
```

Other fuzz targets include `replay`, `main_line`, `import`, `fen`, `epd`, `san` and `uci`.

Run `just --list` to see all available commands.

### Project structure

```text
crates/                  # Released crates: lucena, edwards, luigi
lucena-conformance/      # Perft, differential tests and comparison benchmarks
fuzz/                    # Fuzzing targets
xtask/                   # Audit, instruction counts and magic numbers
docs/                    # Design, scope, performance, evaluation and decisions
audit/                   # Audit reports
```

For contributors, a good starting point is:

- [Scope](docs/scope.md) — what Lucena provides and what it deliberately leaves out.
- [Design](docs/design.md) — how the library is structured and implemented.
- [Decisions](docs/decisions/) — the reasoning behind important design choices.
- [Performance](docs/performance.md) — benchmarks and regression methodology.
- [Evaluation](docs/evaluation.md) — comparisons with other Rust chess libraries.
- [Glossary](docs/glossary.md) — the technical terms of chess programming, explained.

The [changelog](CHANGELOG.md) records changes to the crates' behaviour and public API.

## Licence

Lucena, Edwards and Luigi are released under the MIT licence. See [LICENSE](LICENSE).

The licensing choice is deliberate: the published crates are intended to be usable by open-source and commercial applications alike.

No copyleft dependencies are included in the published crates. Independent GPL-licensed implementations are used only in the unpublished conformance and benchmarking workspace, to verify correctness and compare performance.

See [Decision 0012](docs/decisions/0012-gpl-licensed-sources-are-read-never-included.md) and the project's [notices](crates/lucena/NOTICE.md) for further details.

---

*Built with appreciation for the chess and open-source communities.*
