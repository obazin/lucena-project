---
name: debug
description: Find a bug's cause before fixing it — reproduce it, prove a hypothesis with evidence, fix it under a test that failed first. Use for any bug, failing test, perft mismatch, panic or unexpected behaviour.
argument-hint: '<symptom or #issue>'
---

# /debug

The symptom is `$ARGUMENTS`: a description, a failing test or an issue number (`gh issue view <number> --comments`). Ask for one when empty.

Never change code to see whether the problem goes away. Each step below produces evidence; the fix comes last.

## 1. Reproduce

- Make the bug happen on demand, and write down the exact input: the FEN, the move sequence, the PGN bytes, the toolchain.
- Prefer the smallest reproduction that runs alone: a failing unit test in the module concerned, then an integration test.
- A perft mismatch is narrowed by divide: compare the per-move counts with a reference at each depth until one move's subtree differs, then the position after it is the reproduction.
- A bug that cannot be reproduced is not fixed: report what was tried and what would be needed.

## 2. Gather evidence

- Read the error, the panic message and the backtrace whole (`RUST_BACKTRACE=1` is set by the dev shell).
- Read the code the failing path runs, from the public entry point down, before forming any opinion.
- Check the expected value against an independent source (`.claude/rules/testing.md`): a published perft table, a PolyGlot reference hash, the differential test's other library.
- Check what changed: `git log -p` on the files involved, and `git bisect` when the bug appeared between two known commits.

## 3. Prove one hypothesis at a time

- State the hypothesis as a cause and a prediction: "X happens because Y; if so, Z will show".
- Test the prediction without changing behaviour: a narrower test, an assertion, a debugger.
- One hypothesis, one experiment. Remove temporary output once it has answered.
- After three hypotheses disproved, stop and report to the user: the reproduction, the evidence, the hypotheses ruled out.

## 4. Fix under a failing test

Follow `.claude/rules/testing.md`:

1. Write the test that reproduces the bug, at the lowest level that shows it. Run it: it must fail, for the reason found in step 3.
2. Fix the cause, not the symptom: the smallest change that makes the test pass.
3. Run the test, then the gates of `.claude/rules/quality-gates.md`, and `just perft` when the fix touches move generation, `play` or legality.
4. Search for the same mistake elsewhere (ast-grep, `.claude/rules/code-search.md`) and fix each occurrence under its own test.
5. Commit with a title saying what the fix changes (`.claude/rules/git.md`): `fix(moves): refuse an en passant capture that exposes the king (#<number>)`.

## Forbidden

- Changing code before the cause is proved.
- Several changes at once, or retrying the same thing hoping for another outcome.
- Silencing the symptom: catching and ignoring an error, loosening an assertion, skipping or deleting a failing test, changing an expected value to judith's output.
- Leaving debug output behind.
