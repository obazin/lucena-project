---
paths:
    - 'crates/lucena/**'
    - 'crates/edwards/**'
---

# Performance

Each contract on a hot path is measured beside the libraries that offer the same one; where lucena is the slower, `docs/performance.md` says so and why (`docs/decisions/0024-the-api-exposes-contracts-and-presumes-no-use.md`). Speed is measured, never assumed.

## Mandatory

- The hot paths (move generation, `play`, legality, hashing, SAN and UCI conversion, PGN tokenizing) do not allocate.
- Tables are computed at compile time by `const fn`: no build script, no lazy initialisation at runtime.
- A change to a hot path is benchmarked before and after with `just bench`, and `docs/performance.md` gets the new figures, beside shakmaty's and chess's on the same machine.
- A new hot path gets a workload in `lucena-conformance/examples/workloads.rs`, which CI counts.
- `unsafe` is denied by the workspace lint. A module allows it only with the user's agreement, a benchmark showing the gain, `#[expect(unsafe_code, reason = "…")]` and a `// SAFETY:` comment on the three lines before each use (the audit checks the comment).

## Forbidden

- An optimisation without a benchmark showing it.
- A slowdown of the perft or PGN benchmarks beyond 5 % without the user's agreement.
