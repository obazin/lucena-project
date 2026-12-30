---
paths:
    - 'lucena/**'
    - 'edwards/**'
    - 'aron/**'
    - 'luigi/**'
---

# The public API

## Mandatory

- Every identifier in full words; the chess standards are kept as names (`Fen`, `Epd`, `San`, `Uci`, `Pgn`, `Zobrist`).
- The API covers `lucena/docs/scope.md`: a public item outside it is proposed to the user before it is added.
- Parsing untrusted input never panics: it returns a typed error implementing `std::error::Error`, its enum `#[non_exhaustive]` (the audit checks every public enum whose name ends with `Error`).
- No public field: invariants (a square below 64, a legal position) hold from construction (the audit checks).
- Small values (`Square`, `Bitboard`, `Move`, the board) are `Copy`; a pure function returning a value is `#[must_use]`.
- A function with a precondition (`play_unchecked`) states it under a `# Preconditions` heading of its doc comment, and checks it with `debug_assert!`.
- A breaking change bumps the minor version while lucena is below 1.0, and goes to `lucena/CHANGELOG.md`.

## Forbidden

- `unwrap`, `expect` or `panic!` in library code outside tests; a case the types cannot rule out is an error value or a `debug_assert!`.
- Exposing internal tables or representation details (magic numbers, bit layouts) as public API.
- Variants and Chess960: lucena is standard chess only.
