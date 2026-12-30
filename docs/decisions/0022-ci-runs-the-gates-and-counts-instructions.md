# 0022: CI runs the gates, and counts instructions

Date: 2026-12-30. Status: accepted.

## Context

The gates run on the machine of whoever makes a change, which is enough for one person and not for an open repository. Two of them need more than one machine or more than a moment: fuzzing finds more the longer it runs, and a slowdown is seen only against an earlier build. The machines of a CI service are shared: the time of the same build moves there by more than the 5 % that `.claude/rules/performance.md` allows.

## Decision

- CI runs the recipes of the `Justfile`, in a shell of the flake that pins the same tools as the dev shell. A workflow holds no check of its own.
- On every pull request into `main` and every push to it, and never for `develop`, whose changes pass the gates locally: the gates, perft and the differential tests, the audit with no dimension below the newest report's, the tests on macOS and Windows, a minute of fuzzing a target, and the performance check.
- The performance check compares instructions, not time: the hot paths of a change and of its base, built and counted on one machine, within 5 %. A slowdown agreed to is named in a commit by a line `Slowdown-agreed: <why>`.
- Every week: ten minutes of fuzzing a target from the corpus of the weeks before, the advisories on the dependencies, and the hot paths against the last release.
- The actions used are pinned by commit, and a workflow can only read the repository.

## Consequences

- A failure in CI is reproduced locally by the same command.
- Instructions leave out what the memory and the branch predictor cost: the figures of `docs/performance.md`, and the proof that an optimisation is one, still come from benchmarks on a quiet machine.
- Windows has no Nix, so its tests, and those of macOS, take the toolchain from rustup, at the `rust-version` of the manifests.
