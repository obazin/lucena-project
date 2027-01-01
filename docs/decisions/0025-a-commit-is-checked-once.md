# 0025: A commit is checked once by CI

Date: 2027-01-01. Status: accepted. Supersedes the point of decision 0022 that has CI check every push to `main`; the rest of 0022 stands.

## Context

`main` moves by fast-forward (`.claude/rules/git.md`), so the commit that reaches it is the one its pull request tested, with the same hash. CI then ran the same jobs on the same commit a second time, more than ten minutes that could find nothing but what chance brings to the fuzzing, which the weekly run does for longer.

Not running on a push at all would be simpler, and would leave a commit pushed to `main` without a pull request unchecked: nothing on GitHub forbids such a push.

## Decision

- On a push to `main`, a first job asks GitHub whether the run of a pull request has passed on this commit. If one has, the other jobs are skipped.
- In every other case they run: no such run, a failed one, a request that fails, a run by hand.
- That job may read the runs of the repository and nothing else.

## Consequences

- A merge by fast-forward costs a few seconds of CI. A merge commit or a squash made on GitHub has a hash of its own, so it is checked.
- A failure that chance hid from the pull request is no longer seen on the push. The weekly run and the next pull request are what may show it.
- The jobs skipped on `main` leave no cache there, so the first run of a pull request builds from nothing unless an earlier run left `main` a cache for the same lock files.
- Running CI again on a commit that passed is done by hand (`workflow_dispatch`).
