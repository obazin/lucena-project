# 0019: Strategic features are a feature of lucena

Date: 2026-12-30. Status: accepted.

## Context

Open files, passed and isolated pawns, weak squares and outposts are read from the board alone, in under a hundred lines of code and with no dependency. In a crate of their own, `aron`, they could reach lucena's types only through traits, which a program imports to call one method, and the geometry they rest on had to be public. They are no rules of chess: players do not all define an outpost alike.

## Decision

- They are methods of `Board`, in `lucena/src/strategy.rs`, behind the feature `strategy`, off by default. There is no crate `aron`.
- Their definitions may change in a minor version, named in `lucena/CHANGELOG.md`; the values `.claude/rules/frozen-values.md` freezes do not include them.
- The geometry, the files beside a file and the ranks ahead of a pawn, is internal.
- Whether a game is ruled out from leading from one material to another is no strategic feature. It is asked of `Material`, without the feature: `has_too_few_pawns_for`, which is certain since no move adds a pawn, and `has_too_few_pieces_for`, a heuristic that says so.

## Consequences

- A program that wants the rules alone sees nothing of the strategic features; one that wants them turns the feature on and imports no trait.
- They are released with lucena, so their names are part of its API.
- The gates build lucena with the feature and without it.
