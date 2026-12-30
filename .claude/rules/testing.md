---
paths:
    - 'crates/lucena/**'
    - 'crates/edwards/**'
    - 'crates/luigi/**'
    - 'lucena-conformance/**'
    - 'xtask/**'
---

# Testing: test first

A test is written before the code it checks, and is seen failing first.

## Mandatory

- New or changed logic starts with a test that fails for the right reason, run and seen failing, then the smallest code that makes it pass.
- A bug fix starts with a test that reproduces the bug (`/debug`), at the lowest level that shows it.
- Unit tests go in the module's `#[cfg(test)] mod tests`; tests crossing modules in the crate's `tests` directory; perft and the differential tests in the integration tests of `lucena-conformance/`.
- Chess rules are checked against references independent of lucena: published perft counts and PolyGlot hashes, with their source cited beside them; shakmaty's and pgn-reader's outputs in differential tests.
- Every parser (FEN, EPD, SAN, UCI, PGN) has a test for each error it can return, and for input that must not panic: truncated, oversized, non-UTF-8.
- A test is deterministic: no network, no wall-clock timing; fixtures in a `fixtures` directory beside the crate's tests, randomness from a fixed seed.

## Forbidden

- Writing logic before its test.
- Making a suite pass by deleting, skipping (`#[ignore]`) or weakening a test, unless the user agrees that the test is wrong.
- An expected value taken from lucena's own output: a perft count, a SAN string or a hash comes from an independent source.
- A test that passes without the code it checks: run it failing first.
