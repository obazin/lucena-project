# 0005: The move list holds 321 moves

Date: 2026-12-21. Status: accepted.

## Context

Legal moves are generated into a fixed-capacity list on the stack, never the heap (`lucena/docs/design.md`). Its capacity must hold every legal move of every position lucena accepts, or a move would be lost. 218 is the most legal moves a position reachable from the starting one can have, but decision 0003 accepts positions no game reaches, within bounds on the pieces and the checkers, and left open whether such a position can have more than 218. Settling that by search would prove a figure for one set of bounds only; a count from the bounds themselves holds for every position they admit.

## Decision

- The list holds 321 moves: an upper bound on the legal moves of any position `Position::from_setup` accepts, counted from the most each piece can have on an empty board.
- Decision 0003 gives a side one king, at most 16 pieces, and no more promoted pieces than missing pawns, a promoted piece being a queen beyond the first, or a rook, a bishop or a knight beyond the second. Each of the 8 pawns is thus either a pawn, with at most 12 moves (a push and two captures, each promoting to four roles), or a promoted piece, with at most 27 moves as a queen. The most is reached with all 8 promoted to queens: 9 queens × 27 + 2 rooks × 14 + 2 bishops × 13 + 2 knights × 8 + 8 king moves = 243 + 28 + 26 + 16 + 8 = 321.
- Castling adds no move beyond the king's 8: a king that can castle stands on its starting square, where it has at most 5 steps and 2 castlings.
- Only the side to move counts, and en passant adds no move beyond a pawn's 12.
- The list is initialised in safe code; a list left uninitialised would need `unsafe` (`.claude/rules/performance.md`).

## Consequences

- No position lucena accepts can overflow the list, reachable or not, and the question decision 0003 left to milestone 3 is settled. This decision supersedes the 218-move list that decision 0003 names in its context and consequences.
- The list takes 1,284 bytes of stack instead of 872, and its initialisation is measured by the benchmarks of milestone 3.
- A change to the bounds of decision 0003 revisits this count.
