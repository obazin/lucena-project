# lucena-project

The Rust workspace of lucena, one folder per crate at the root. Chess rules for standard chess in Rust, MIT-licensed: bitboards, legal move generation, FEN, EPD, SAN, UCI, Zobrist hashing, with the strategic features of a position behind a feature (`lucena`), a streaming PGN reader, with the main line of a game and its hash behind a feature (`edwards`), and tools around PGN files (`luigi`). `lucena-conformance` holds perft and the differential tests; `xtask` the deterministic audit and the search of the magic numbers (`just magics`). lucena is the base other programs build on and knows nothing of them (`.claude/rules/independence.md`).

## Mandatory rules

The rules live in `.claude/rules/`, one file per topic, each stating what is mandatory and what is forbidden. Claude Code loads a rule without `paths` in every session, and a scoped rule when a file it covers is read or edited. Before planning or writing in an area, read the rule files this index lists for it. A task that breaks a rule is not done.

| Rule | Governs | Applies to |
|---|---|---|
| [`independence.md`](.claude/rules/independence.md) | lucena names none of its users; dependencies go one way | everywhere |
| [`clean-room.md`](.claude/rules/clean-room.md) | GPL-licensed sources read for research, never included; licences of dependencies | everywhere |
| [`quality-gates.md`](.claude/rules/quality-gates.md) | The checks a task passes before it is done; no CI while private | everywhere |
| [`frozen-values.md`](.claude/rules/frozen-values.md) | Hashes and writers' output that users store | everywhere |
| [`documentation.md`](.claude/rules/documentation.md) | Docs describe the present; decisions; no hard wrap | everywhere |
| [`code-search.md`](.claude/rules/code-search.md) | ast-grep and the LSP over text search | everywhere |
| [`git.md`](.claude/rules/git.md) | Branches, commit titles, squashing, fast-forward merges | everywhere |
| [`testing.md`](.claude/rules/testing.md) | Test first, against independent references; no weakened tests | `lucena/**`, `edwards/**`, `luigi/**`, `lucena-conformance/**`, `xtask/**` |
| [`api.md`](.claude/rules/api.md) | Names, errors, invariants and scope of the public API | `lucena/**`, `edwards/**`, `luigi/**` |
| [`performance.md`](.claude/rules/performance.md) | No allocation on hot paths, benchmarks, `unsafe` | `lucena/**`, `edwards/**` |

## Workflows

Skills in `.claude/skills/`: `/prepare-issue <demand>` challenges a demand until its scope and impacts are clear, then proposes the issue in plan mode and creates it once approved, as an epic with ordered sub-issues when it is large; `/implement-issue <#number>` takes an issue from branch to reviewed, tested commits, and an epic's children wave by wave on one integration branch; `/audit` runs the deterministic audit and an unscored review; `/debug <symptom>` finds a bug's cause before fixing it under a failing test. Two agents (`.claude/agents/`) review adversarially after a change: `chess-rules-reviewer` the rules code (move generation, legality, notation, hashing), and `input-reviewer` what reads bytes from outside (the PGN reader, the loose readings, the main line, the file tools). The context7 MCP server (`.mcp.json`) gives current documentation of crates and tools.

## Where the knowledge lives

Each crate's documents live in its folder, lucena's in `lucena/`, which also holds those every crate shares (the design, the decisions, the changelog); the root holds what serves the whole workspace. A path in a document or a comment is written from the repository's root.

| Document | What it holds |
|---|---|
| [`README.md`](README.md) | The workspace: the state of each crate, the commands, the gates, the layout; each crate has its own `README.md` |
| [`lucena/docs/scope.md`](lucena/docs/scope.md) | What lucena provides, and what it leaves out |
| [`lucena/docs/design.md`](lucena/docs/design.md) | The architecture and the choices behind it |
| [`lucena/docs/roadmap.md`](lucena/docs/roadmap.md) | The milestones |
| [`lucena/docs/decisions/`](lucena/docs/decisions/) | The decision records |
| [`lucena/docs/performance.md`](lucena/docs/performance.md) | How speed is measured, and the figures |
| [`lucena/docs/releasing.md`](lucena/docs/releasing.md) | How a release is made, and what it freezes |
| [`edwards/docs/main-line.md`](edwards/docs/main-line.md) | The main line of a game as text, and its hash: frozen |
| [`lucena/CHANGELOG.md`](lucena/CHANGELOG.md) | The changes of the published crates' behaviour and API |
| [`docs/audit.md`](docs/audit.md) | The deterministic audit (`just audit`) |
| [`lucena/NOTICE.md`](lucena/NOTICE.md) | The projects lucena takes ideas or code from |

## Commands

Run everything inside the dev shell (`direnv` / `nix develop`), which pins the toolchain and installs the commit hooks (`.githooks/`). `just --list` lists the commands: `just check` runs every gate, `just perft` the conformance suites, `just audit` scores the codebase.
