# 0003: Validation bounds piece counts and checkers

Date: 2026-12-21. Status: accepted.

## Context

A `Position` is a setup checked once, when it is built, so that move generation can rely on it without checking again. Milestone 3 generates the legal moves into a fixed-capacity list on the stack, 218 moves, the most any reachable position has (`lucena/docs/design.md`), and settles legality with check masks built for one checker or two, the most a move can give. A setup with ten queens, or three pieces giving check, breaks both: the first can have more legal moves than the list holds, the second has no check mask. Deciding whether a setup can be reached from the starting position would rule both out, but it is a search, not a check. The checks have to be cheap, exact on what they refuse, and enough for what milestone 3 relies on.

## Decision

- `Position::from_setup` runs ten checks, in this order, and returns the first that fails as a `PositionError`: a king for each side; no more than one; no pawn on rank 1 or 8; at most 16 pieces a side; at most 8 pawns a side; no more promoted pieces than missing pawns (queens beyond 1, rooks, bishops and knights beyond 2 each, at most 8 less the pawns); each castling right with its king and its rook on their starting squares; an en passant square that follows a two-square advance of the side not to move (on its third rank, the pawn just past it, it and the square the pawn came from empty); the side not to move not in check; at most two pieces checking the side to move.
- Each check refuses only setups no game can reach: a promotion uses up a pawn, a castling right is lost when its king or rook moves, a move cannot leave its own king in check or give check with three pieces. A reachable position is never refused.
- The en passant square is kept when it agrees with the board, whether or not a pawn can capture there (decision 0002).
- `Position::from_setup_lenient` drops each castling right and the en passant square that the board contradicts, then runs the same checks; nothing else is repaired.
- Not checked: a halfmove clock above 0 beside an en passant square, double checks no move can give (two sliders along the same line), and whether the position can be reached.

## Consequences

- Move generation can assume one king a side, at most two checkers, and no more material than a game can reach, the bounds its two-checker masks need. The 218-move bound is proven for reachable positions; whether an unreachable position within these bounds can exceed it is checked when move generation is built, milestone 3.
- Some unreachable positions are accepted, those within the bounds; a program that needs reachability checks it itself.
- The checks read bitboards only, with no allocation, so building a position costs little beside reading its FEN.
