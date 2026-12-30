# lucena-project

Chess libraries in Rust, MIT-licensed, for standard chess: the rules (`lucena`), a streaming PGN reader (`edwards`), tools around PGN files (`luigi`) and the strategic features of a position (`aron`). Each crate is a folder at the root of this workspace. Any program can depend on them, whatever its own licence.

## Status

No crate is released yet: every version is `0.0.0`, and the first release, 0.1.0 of `lucena` and `edwards`, is the next milestone (`lucena/docs/roadmap.md`).

| Crate | State |
|---|---|
| [`lucena`](lucena/README.md) | Complete for its first release: the board, positions, legal moves, play, the outcome of a game, FEN, EPD, SAN, UCI and the PolyGlot Zobrist hash. Checked by perft and by differential tests, and faster than shakmaty on every measured path (`lucena/docs/performance.md`). |
| [`edwards`](edwards/README.md) | Complete for its first release: the reader and its visitor, the replay of a main line, the reading of moves and `FEN` tags as stored games write them and, behind the feature `line-hash`, the main line of a game as text and its hash, both frozen (`edwards/docs/main-line.md`). |
| [`luigi`](luigi/README.md) | Working, not published: files opened whatever their encoding, their games cut where the reader finds them, tags and batches read by several threads. |
| [`aron`](aron/README.md) | Working, not published. |

Outside its scope, for good: chess variants and Chess960 (`lucena/docs/scope.md`).

## Crates

| Crate | What it is | Depends on |
|---|---|---|
| `lucena` | The rules: squares, bitboards, the board, positions, legal moves, FEN and EPD, SAN, UCI, Zobrist hashes. | nothing |
| `edwards` | A streaming PGN reader calling a visitor for each tag, move, comment, variation and result, in place and without allocating. With the feature `line-hash`, the main line of a game as text and its SHA-256. | `lucena`; `sha2` with the feature |
| `luigi` | Tools around PGN files: files opened as UTF-8 whatever their encoding, a slicer into games, a dispatcher across threads, the tags of each game, a simplified import in batches. | `edwards`, `lucena`, and four crates for encodings, memory maps and errors |
| `aron` | Strategic features of a position: open files, passed and isolated pawns, weak squares, outposts, material counts. | `lucena` |
| `lucena-conformance` | Not published: perft, and differential tests against other chess libraries, the only place a GPL-licensed crate appears (`.claude/rules/clean-room.md`). | `lucena`, `edwards` |
| `xtask` | Not published: the workspace's tooling, the deterministic audit and the search of the magic numbers of the slider attack tables. | none of the crates above |

## Using the crates

Until the first release, a program depends on them by git, every crate at the same revision:

```toml
[dependencies]
lucena = { git = "https://github.com/obazin/lucena-project", rev = "<commit>" }
edwards = { git = "https://github.com/obazin/lucena-project", rev = "<commit>", features = ["line-hash"] }
```

Each crate's README shows it at work, and its examples run as doc tests.

## Quick start

Everything runs inside the dev shell (`direnv allow`, or `nix develop`), which pins the toolchain and the cargo tools and installs the commit hooks.

```bash
just check             # every gate: formatting, Clippy, tests, doc tests, rustdoc, dependency policy
just perft             # the perft and conformance suites, optimised
just bench             # the benchmarks (lucena/docs/performance.md)
just audit             # the deterministic audit: writes audit/<date>-audit.md and .json
just rules             # the rule checks alone
just fuzz reader       # fuzz a target of lucena/fuzz/ for ten minutes: reader, replay, main_line, notation or import
```

`just --list` lists them all.

## Quality gates

There is no CI while the repository is private: every check runs locally (`.claude/rules/quality-gates.md`).

- **`just check`** before a task is done, and `just perft` when the rules code changes.
- **The commit hooks** (`.githooks/`): the rule checks on the staged files, formatting, rustdoc, the dependency policy when a manifest changes, and the form of the commit's title.
- **`just audit`** scores the tree from what tools measure, with fixed thresholds, so that two runs on one commit give the same score (`docs/audit.md`). The reports are in `audit/`.
- **Independent references**: perft counts and PolyGlot hashes from their published sources, and the output of other libraries in differential tests (`.claude/rules/testing.md`).

## Project layout

```
lucena/                  # the rules
├── src/                 # one module per notion: square, bitboard, board, position, generation, play, fen, san, uci, zobrist…
├── benches/             # criterion benchmarks
├── fuzz/                # fuzz targets, a workspace of their own
└── docs/                # scope, design, roadmap, performance, decisions/
edwards/                 # the PGN reader
├── src/                 # tokens, reader, visitor, replay, words, start_tags, fen_tag, main_line
├── tests/fixtures/      # PGN files and the main line's conformance cases
└── docs/main-line.md    # the main line of a game and its hash
luigi/                   # tools around PGN files
aron/                    # strategic features of a position
lucena-conformance/      # perft and differential tests
xtask/                   # the audit and the magic numbers
audit/                   # the audit reports
docs/audit.md            # how the audit scores
.claude/                 # the rules, skills and agents of the agent harness
.githooks/               # the commit hooks
```

## Where to look first

- **`lucena/docs/scope.md`**: what lucena provides and what it leaves out.
- **`lucena/docs/design.md`**: the architecture and the choices behind it; `lucena/docs/decisions/` holds one record per decision.
- **`CLAUDE.md`**: the index of the mandatory rules in `.claude/rules/`, of the skills and agents, and of the documents. Read it before changing anything, with an agent or without.
- **`lucena/CHANGELOG.md`**: every change of the published crates' behaviour or API.
- **`lucena/NOTICE.md`**: the projects lucena takes ideas or code from.

## Working with an agent

The repository carries a harness for Claude Code. Rules in `.claude/rules/` state what is mandatory and what is forbidden, one topic per file, and the audit checks those a search can verify. Skills take a piece of work from a demand to commits: `/prepare-issue`, `/implement-issue`, `/debug` and `/audit`. Two agents review what a command cannot: `chess-rules-reviewer` the rules code, and `input-reviewer` what reads bytes from outside. `CLAUDE.md` describes them.

## Licence

MIT, see `LICENSE`. shakmaty and pgn-reader, both GPL-3.0, are dev-dependencies of `lucena-conformance` alone, to compare with; none of their source is included here.
