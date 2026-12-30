---
name: implement-issue
description: Branch from develop for a GitHub issue, plan it, implement it test first with atomic commits following every lucena rule, review the branch in up to three passes, then run every gate. Given an epic, implements its child issues wave by wave on one integration branch.
argument-hint: '#<issue-number or epic-number>'
disable-model-invocation: true
---

# /implement-issue — implement a GitHub issue end-to-end

Take the GitHub issue passed in `$ARGUMENTS` (a number with a leading `#`), implement everything required to close it on a dedicated branch, commit each step atomically, and review it until a code review of the branch finds nothing actionable, within three passes. When the issue is an epic, follow [Epic mode](#epic-mode) instead.

## 0. Resolve the issue

- Strip the leading `#` to get the bare number. If no number was passed, stop and ask for one.
- Read it fully: `gh issue view <number> --comments`, the body and every comment.
- If the issue is an epic (the `epic` label, a title starting with `Epic:`, or sub-issues: `gh api repos/{owner}/{repo}/issues/<number> -q .sub_issues_summary.total` above 0), go to [Epic mode](#epic-mode).
- Follow every reference the issue makes (linked issues, file paths) until the scope is complete.
- Restate in two or three sentences what "done" means. If the issue is ambiguous, resolve it with `AskUserQuestion` **before** branching.

## 1. Create the working branch

- Confirm a clean working tree: `git status --short`. If there are uncommitted changes, stop and ask.
- Bring `develop` up to date: `git fetch origin develop`, then fast-forward it (`git switch develop && git merge --ff-only origin/develop`). If they have diverged, stop and ask.
- Branch off `develop` as `.claude/rules/git.md` says: `git switch -c issue-<number>-<short-slug> develop`.

## 2. Plan (plan mode)

- Enter plan mode (`EnterPlanMode`) and investigate read-only: the modules, types and tests the issue touches, the rules covering them (`CLAUDE.md` indexes them).
- Break the work into discrete, independently committable steps; each step that adds logic names the test written first and the independent source of its expected values (`.claude/rules/testing.md`).
- Name the public items added or changed and check them against `lucena/docs/scope.md` (`.claude/rules/api.md`); an item outside it is a question in the plan.
- Name the benchmarks a hot-path change runs (`.claude/rules/performance.md`) and the reviewer it needs (`chess-rules-reviewer` for move generation, legality, notation or hashing; `input-reviewer` for what reads bytes from outside in `edwards/` or `luigi/`).
- Present the plan with `ExitPlanMode` and wait for approval. Do not edit any file before.

## 3. Implement — one atomic commit per step

Track the work with `TaskCreate` / `TaskUpdate`, one task per step.

- Complete one step, get it green (`cargo clippy --workspace --all-targets -- -D warnings`, `cargo test` of the crate), commit it, then start the next.
- A step that adds or changes logic is written test first: its test, seen failing, then the code, committed together.
- Stage only the step's files, by name.
- Titles follow `.claude/rules/git.md`: `feat(fen): read the halfmove clock and fullmove number (#<number>)`.
- Every rule of `.claude/rules/` applies; read those covering a step's files before writing it.

## 4. Review loop — at most three passes

1. Run `/code-review high issue-<number>-<short-slug>` on the branch, and check that the files it reviewed are those of `git diff --name-only develop...HEAD`; if not, say so and stop. When the branch touches move generation, legality, notation or hashing, also dispatch the `chess-rules-reviewer` agent on it; when it touches what reads bytes from outside in `edwards/` or `luigi/`, the `input-reviewer` agent.
2. Triage every finding; fix every correctness bug and valid quality finding. A rejected finding goes in a list with its reason, not re-argued in later passes.
3. Commit each fix where it belongs: a fixup of the step that wrote the code (`git commit --fixup=<sha>`), or its own commit titled with what it changes. Never a title that only says a review happened.
4. Run the next pass. The loop ends when a pass finds nothing actionable, only nits or rejected findings, or after the third pass; then list what is still open, with your view of each.

## 5. Finish

- Run every gate of `.claude/rules/quality-gates.md` (`just check`, and `just perft` when it applies). A failure is fixed and committed like a review fix.
- Update `lucena/CHANGELOG.md`, `lucena/docs/design.md`, `lucena/docs/scope.md` and the `README.md` of each crate changed for what the issue changed (`.claude/rules/documentation.md`), and `lucena/docs/performance.md` for a measured hot path.
- Fold the fixups: `GIT_SEQUENCE_EDITOR=: git rebase -i --autosquash develop`; when a conflict's resolution is unclear, abort and ask.
- Confirm `git status` is clean and `git log --oneline develop..HEAD` lists one commit per step plus standalone fixes.
- Summarize: the branch, the commits, and how the change meets the issue's "done".
- Do not push or open a PR unless the user asks.

## Epic mode

The epic gets one integration branch, `issue-<epic>-<short-slug>` from `develop`; every child lands on it.

1. **Map it.** List the children (`gh api repos/{owner}/{repo}/issues/<epic>/sub_issues -q '.[] | [.number, .state, .title] | @tsv'` and every `#N` of the epic's task list), read each fully, and order them by their prerequisites and the epic's waves; resolve any disagreement with `AskUserQuestion`. Classify each child as done (closed, or commits titled with its number on the integration branch), in progress (a branch `issue-<child>-*` exists: ask whether to resume) or to do, and show the waves as a table before starting.
2. **Each child** runs §0 to §5, its branch starting from the integration branch, its review based on the integration branch (`git diff --name-only <integration>...HEAD`), its fixups folded onto it; then it lands by `git switch <integration> && git merge --ff-only issue-<child>-<short-slug>` and its branch is deleted.
3. **After each wave**, run the gates and `just perft` on the integration branch, and the `chess-rules-reviewer` or `input-reviewer` agent on what the wave changed, as its files call for; fix confirmed findings through `/debug`, each fix its own commit. Report the wave.
4. **At the end**, run `just audit` and every check of the epic's "Done when"; summarize the commits per child and what is left open; offer to bring the integration branch into `develop` by fast-forward. Never push; closing issues is the user's call.
