# 0006: The outcome is decided from the position alone

Date: 2026-12-21. Status: accepted.

## Context

A position knows its board, the side to move, the castling rights, the en passant square and the two clocks, but not the moves that led to it. Some of the ways a game ends under the FIDE Laws of Chess need only that (checkmate, stalemate, a board on which no mate is possible, the seventy-five-move rule); others need the game's history (threefold and fivefold repetition, Articles 9.2 and 9.6.1), a player's claim (the fifty-move rule, Article 9.3), or the clock of an over-the-board game (Article 6.9). A position's answer must not depend on what it cannot know, and must not change with the order in which a caller asks.

## Decision

- `Position::outcome` returns the first that holds, in this order: `Checkmate { winner }` (Article 5.1.1), `Stalemate` (Article 5.2.1), `InsufficientMaterial` (Article 5.2.2), `SeventyFiveMoveRule` at a halfmove clock of 150 or more (Article 9.6.2); otherwise `None`. Checkmate comes before the seventy-five-move rule because Article 9.6.2 says so for a mate that completes the seventy-five moves, and is reported whatever the clock: a clock above 150 cannot arise in a game played under the Laws, which ended at 150; stalemate and a dead position end the game the moment they arise (Articles 5.2.1 and 5.2.2), so they come before it too.
- Insufficient material is board-wide: no pawn, rook or queen, and either at most one knight or bishop in all, or only bishops, every one on squares of the same colour. These are the material sets with which no series of legal moves, by either side, can mate; the test does not look at whose move it is or at the placement of the pieces beyond the colour of the bishops' squares. Other dead positions, such as locked pawn chains, are not detected: finding them needs a search.
- The fifty-move rule is a claim, not an ending: `Position::can_claim_fifty_move_draw` says whether the halfmove clock is 100 or more, the threshold of Article 9.3, and `outcome` ignores it. The player to move may claim then (Article 9.3.2).
- `Outcome` is `#[non_exhaustive]`, so an ending decided from the position alone can be added without a breaking change.

## Consequences

- Repetition is the caller's to decide, from the game it holds; a later capability of lucena can do it over a sequence of positions and their hashes.
- Article 6.9, where a player whose flag falls loses unless the opponent cannot mate with any series of legal moves, judges one side's material; it needs a per-side test that lucena does not provide.
- A claim on a move about to be played (Article 9.3.1) is judged on the position after that move, with `can_claim_fifty_move_draw`; there the claimant is no longer the player to move.
- `None` from `outcome` does not mean the game goes on: repetition, and positions dead for a reason other than their material (locked pawns, a single legal move leaving bare kings), are not decided.
