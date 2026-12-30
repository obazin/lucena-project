# The deterministic audit

## What it is

`just audit` (`xtask/src/audit.rs`) measures the workspace with tools and scores it with fixed thresholds. It writes `audit/<date>-audit.md`, the report, and `audit/<date>-audit.json`, a snapshot the next run compares against. `/audit` runs it, then appends a review of what no command can check; that review never changes the score.

## Why

A score computed from findings an agent reads off the code varies with the reading. This score is a function of the tree and of the tools the dev shell pins, so two runs on the same commit give the same snapshot, and a change in the score is a change in the code.

## How it scores

Each metric is a number a command produces. It scores 10 at its good value or better and 0 at its bad value or worse, linearly in between. A dimension scores the mean of its metrics, and the total is the weighted sum of the five dimensions:

| Dimension | Weight | Metrics |
|---|---|---|
| Correctness | 30 % | failing test suites; Clippy warnings; `unwrap`/`expect` per 10,000 code lines of production Rust |
| Robustness | 25 % | rule-check violations; line coverage of production Rust; failing consistency gates (dependency policy of the workspace and of the fuzz targets, lock file, lucena and edwards building without their features) |
| Isolation | 20 % | share of production files over 400 code lines; share of functions over 60 code lines |
| Simplicity | 15 % | duplicated code lines; share of functions of cyclomatic complexity over 15 |
| Readability | 10 % | files rustfmt would change; rustdoc warnings; paths named in the docs that do not exist |

The good and bad values are the `METRICS` table of `xtask/src/score.rs`, their single source. Changing a threshold or a weight changes what every later score means, so the first report it applies to says so.

**The tools.** Tests and coverage: `cargo llvm-cov`, reading profiles with rustc's own LLVM tools (built by `flake.nix`), held to 90 % good and 60 % bad; the doc tests run apart, since coverage does not run them. Lints: `cargo clippy` and `cargo doc`, their JSON messages counted once each, a run that fails without one counting as one; the tests, Clippy and the documentation take lucena with its feature `strategy`, and the documentation edwards with `line-hash`, which no other member turns on in those builds. Function length and complexity: the Rust parser `syn`, where cyclomatic complexity is 1 plus each `if`, loop, extra match arm, match guard, `let … else` and `&&` or `||`. Duplication: runs of 6 significant lines (4 characters or more, trimmed) found twice or more. Dependency policy: `cargo deny check licenses bans sources` against `deny.toml`, for the workspace and for `fuzz/`.

**The rule checks** (`xtask/src/rules.rs`): no GPL-licensed crate outside `lucena-conformance/`, in manifests or sources (`.claude/rules/clean-room.md`); every `unsafe` under a `// SAFETY:` comment (`.claude/rules/performance.md`); no `#[ignore]` test (`.claude/rules/testing.md`); no lint silenced with `#[allow]` (`.claude/rules/quality-gates.md`); no public field and no public error enum without `#[non_exhaustive]` in the crates `.claude/rules/api.md` covers; a `LICENSE` in each library crate, the same as the root's (`.claude/rules/clean-room.md`); a `README.md` in each library crate and no hard-wrapped Markdown (`.claude/rules/documentation.md`); the index in `CLAUDE.md` matching the frontmatter of each `.claude/rules/` file. `just rules [FILE…]` runs them alone, on the given files, and exits non-zero on a violation: `.githooks/pre-commit` runs it on every commit.

**What counts as production code.** The Rust files under `crates/lucena/src/`, `crates/edwards/src/` and `crates/luigi/src/`, without `#[cfg(test)]` and `#[test]` items wherever they sit, and without the files of out-of-line `#[cfg(test)] mod name;` modules. Sizes count code lines: comments and blank lines are left out, since the project asks for doc comments and they should cost nothing. Size and complexity are shares of all files or functions, so the codebase growing does not lower the score by itself.

**Outside the score.** RUSTSEC advisories (`cargo audit`) depend on the day's advisory database, so the report lists them without scoring them, crates unmaintained, unsound or yanked with the vulnerabilities; `--skip-advisories` leaves them out. The chess rules, the reading of input nobody controls, code copied from GPL-licensed sources, the rest of the public API, the frozen values, naming and the docs against the code are what `/audit`'s review covers.

**Since the audit of 2026-12-30.** The rule checks gained the four above on lints, the public API and the READMEs; the consistency gates went from two to five, with the same thresholds; a result such as `1/2-1/2` is no longer read as a path. Scores before that date were computed without them.

## Running it

Inside the dev shell, from a clean working tree when the report is meant to describe a commit (the report says when the tree was not clean):

```bash
just audit                    # writes audit/<date>-audit.md and .json
just audit --no-regression    # the same, and fails when a dimension scores below the newest report's: the gate CI runs
just audit --skip-advisories  # without the network
just rules                    # the rule checks alone
```

It writes nothing else in the repository: the coverage report goes to the system's temporary directory.
