# Git

## Mandatory

- Work on a branch from `develop`; an issue's branch is `issue-<number>-<short-slug>`.
- A commit title is `type(domain): summary`, the type one of `feat`, `fix`, `refactor`, `perf`, `test`, `docs`, `build`, `chore`, `style`, `spike`, the domain the area changed (`board`, `moves`, `fen`, `san`, `uci`, `zobrist`, `pgn`, `conformance`, `audit`, `harness`, …), and the issue number when there is one: `fix(san): disambiguate by file before rank (#12)`. `.githooks/commit-msg` refuses any other form.
- Before a branch is merged, its history is squashed into themed commits.
- A branch reaches `develop`, and `develop` reaches `main`, by fast-forward.

## Forbidden

- A title that names the process instead of the change: `address review findings`, `fix stuff`, `wip`.
- Committing to `develop` or `main` directly, or a merge commit.
- Pushing, force-pushing or rewriting published history unless the user asked for it.
