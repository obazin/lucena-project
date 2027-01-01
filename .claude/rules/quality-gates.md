# Quality gates

The checks run locally, inside the dev shell (`direnv` / `nix develop`), and again in CI (`.github/workflows/ci.yml`), by the same recipes of the `Justfile` in the flake's shell `ci`. A check is added to a recipe, never to a workflow alone, so that a CI failure is reproduced with one command.

## Mandatory

- Before a task is done: `just check`, which runs `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, the tests and the doc tests, `cargo check` of the fuzz targets, rustdoc with `-D warnings`, and `cargo deny check licenses bans sources`.
- A change to move generation, `play`, legality or the board representation also passes `just perft`, the perft and conformance suites in release mode.
- `.githooks/pre-commit` passes: the rule checks on the staged files, formatting, rustdoc with `-D warnings`, and the dependency policy when a manifest changes. `.githooks/commit-msg` checks the title against `.claude/rules/git.md`.
- A change to `crates/edwards/` or `crates/luigi/` that reads bytes from outside (the tokenizer, the reader, the loose readings, the main line, encodings, memory maps, slicing, threads) is reviewed by the `input-reviewer` agent; a change to the rules code by the `chess-rules-reviewer` agent.
- CI runs for `main` only, on the pull requests into it and on a push to it of a commit no pull request's run has passed (`docs/decisions/0025-a-commit-is-checked-once.md`), and is green before `develop` reaches it; on `develop` the local gates stand alone. It checks: the gates, the tests on macOS and Windows, perft and the differential tests, the audit with no dimension below the newest report's, the instructions of the hot paths within 5 % of the base's (`just performance`), and a minute of fuzzing a target. A slowdown the user agreed to is named in a commit of the change by a line `Slowdown-agreed: <why>`.
- The weekly run (`.github/workflows/weekly.yml`) is read: a fuzz finding becomes a failing test, a new advisory an update or a reasoned entry of `deny.toml`.
- `just audit` gives the score (`docs/audit.md`); its figures are never edited by hand.

## Forbidden

- Committing with a failing gate.
- An action in a workflow that is not pinned by its commit, or a workflow that asks for more than it needs (`permissions: contents: read`).
- Silencing a lint without a reason: `#[expect(lint, reason = "…")]`, never `#[allow]` (the audit checks).
- Bypassing a hook with `--no-verify` unless the user asked for it.
