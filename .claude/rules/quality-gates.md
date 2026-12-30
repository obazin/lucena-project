# Quality gates

lucena has no CI while its repository is private: every check runs locally, inside the dev shell (`direnv` / `nix develop`).

## Mandatory

- Before a task is done: `just check`, which runs `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, the tests and the doc tests, `cargo check` of the fuzz targets, rustdoc with `-D warnings`, and `cargo deny check licenses bans sources`.
- A change to move generation, `play`, legality or the board representation also passes `just perft`, the perft and conformance suites in release mode.
- `.githooks/pre-commit` passes: the rule checks on the staged files, formatting, rustdoc with `-D warnings`, and the dependency policy when a manifest changes. `.githooks/commit-msg` checks the title against `.claude/rules/git.md`.
- A change to `crates/edwards/` or `crates/luigi/` that reads bytes from outside (the tokenizer, the reader, the loose readings, the main line, encodings, memory maps, slicing, threads) is reviewed by the `input-reviewer` agent; a change to the rules code by the `chess-rules-reviewer` agent.
- `just audit` gives the score (`docs/audit.md`); its figures are never edited by hand.

## Forbidden

- Committing with a failing gate.
- Silencing a lint without a reason: `#[expect(lint, reason = "…")]`, never `#[allow]` (the audit checks).
- Bypassing a hook with `--no-verify` unless the user asked for it.
