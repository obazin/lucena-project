# lucena-project

The Rust workspace of lucena: the released crates in `crates/`, the tooling beside them. Chess rules for standard chess in Rust, MIT-licensed: bitboards, legal move generation, FEN, EPD, SAN, UCI, Zobrist hashing, with the strategic features of a position behind a feature (`lucena`), a streaming PGN reader, with the main line of a game and its hash behind a feature (`edwards`), and tools around PGN files (`luigi`). `lucena-conformance` holds perft and the differential tests; `xtask` the deterministic audit, the count of instructions and the search of the magic numbers (`just magics`); `fuzz/` the fuzz targets. lucena is the base other programs build on and knows nothing of them (`.claude/rules/independence.md`).

## Mandatory rules

The rules live in `.claude/rules/`, one file per topic, each stating what is mandatory and what is forbidden. Claude Code loads a rule without `paths` in every session, and a scoped rule when a file it covers is read or edited. Before planning or writing in an area, read the rule files this index lists for it. A task that breaks a rule is not done.

| Rule | Governs | Applies to |
|---|---|---|
| [`independence.md`](.claude/rules/independence.md) | lucena names none of its users; dependencies go one way | everywhere |
| [`clean-room.md`](.claude/rules/clean-room.md) | GPL-licensed sources read for research, never included; licences of dependencies | everywhere |
| [`quality-gates.md`](.claude/rules/quality-gates.md) | The checks a task passes before it is done; CI runs them again | everywhere |
| [`frozen-values.md`](.claude/rules/frozen-values.md) | Hashes and writers' output that users store | everywhere |
| [`documentation.md`](.claude/rules/documentation.md) | Docs describe the present; decisions; no hard wrap | everywhere |
| [`code-search.md`](.claude/rules/code-search.md) | ast-grep and the LSP over text search | everywhere |
| [`git.md`](.claude/rules/git.md) | Branches, commit titles, squashing, fast-forward merges | everywhere |
| [`testing.md`](.claude/rules/testing.md) | Test first, against independent references; no weakened tests | `crates/lucena/**`, `crates/edwards/**`, `crates/luigi/**`, `lucena-conformance/**`, `xtask/**` |
| [`api.md`](.claude/rules/api.md) | Names, errors, invariants and scope of the public API | `crates/lucena/**`, `crates/edwards/**`, `crates/luigi/**` |
| [`performance.md`](.claude/rules/performance.md) | No allocation on hot paths, benchmarks, `unsafe` | `crates/lucena/**`, `crates/edwards/**` |

## Workflows

Skills in `.claude/skills/`: `/prepare-issue <demand>` challenges a demand until its scope and impacts are clear, then proposes the issue in plan mode and creates it once approved, as an epic with ordered sub-issues when it is large; `/implement-issue <#number>` takes an issue from branch to reviewed, tested commits, and an epic's children wave by wave on one integration branch; `/audit` runs the deterministic audit and an unscored review; `/debug <symptom>` finds a bug's cause before fixing it under a failing test. Two agents (`.claude/agents/`) review adversarially after a change: `chess-rules-reviewer` the rules code (move generation, legality, notation, hashing), and `input-reviewer` what reads bytes from outside (the PGN reader, the loose readings, the main line, the file tools). The context7 MCP server (`.mcp.json`) gives current documentation of crates and tools.

## Where the knowledge lives

`docs/` holds the documents the crates share; each crate's folder in `crates/` holds its README and what is its own (`crates/edwards/docs/main-line.md`). A path in a document or a comment is written from the repository's root.

| Document | What it holds |
|---|---|
| [`README.md`](README.md) | The project for someone who does not know it: the crates, their speed, how they compare, why MIT; each crate's own `README.md` gives its responsibilities, architecture and choices |
| [`docs/scope.md`](docs/scope.md) | What lucena provides, and what it leaves out |
| [`docs/design.md`](docs/design.md) | The architecture and the choices behind it |
| [`docs/glossary.md`](docs/glossary.md) | The words of chess programming, from bitboard to perft, and where each idea lives in lucena |
| [`docs/roadmap.md`](docs/roadmap.md) | The milestones |
| [`docs/decisions/`](docs/decisions/) | The decision records |
| [`docs/performance.md`](docs/performance.md) | How speed is measured, and the figures |
| [`docs/evaluation.md`](docs/evaluation.md) | How lucena, edwards and luigi compare with the other Rust chess libraries, each result explained by what the functions promise and the choices behind them, weak points included |
| [`docs/releasing.md`](docs/releasing.md) | How a release is made, and what it freezes |
| [`crates/edwards/docs/main-line.md`](crates/edwards/docs/main-line.md) | The main line of a game as text, and its hash: frozen |
| [`CHANGELOG.md`](CHANGELOG.md) | The changes of the published crates' behaviour and API |
| [`docs/audit.md`](docs/audit.md) | The deterministic audit (`just audit`) |
| [`crates/lucena/NOTICE.md`](crates/lucena/NOTICE.md) | The projects lucena takes ideas or code from |

## Commands

Run everything inside the dev shell (`direnv` / `nix develop`), which pins the toolchain and installs the commit hooks (`.githooks/`). `just --list` lists the commands: `just check` runs every gate, `just perft` the conformance suites, `just audit` scores the codebase, `just performance <revision>` compares the instructions of the hot paths. CI runs them in `.github/workflows/`.
