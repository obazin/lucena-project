# 0007: The move list holds destination sets

Date: 2026-12-21. Status: accepted. Supersedes 0005.

## Context

Decision 0005 sized a list of moves at 321, enough for every position lucena accepts. Such a list is initialised, and every move built and pushed, at every node of a search, even where only the number of moves is wanted, as at the last level of a perft. The benchmarks of milestone 3 measured the initialisation alone at 15 % of perft from the starting position, and the move generation already computes each piece's legal destinations as one bitboard before splitting it into moves; the pawns' moves are computed fastest for all pawns at once, as shifted sets.

## Decision

- The list holds one entry per piece of the side to move that has a legal move: its origin, its role, and the bitboard of its legal destinations. Castling sits in the king's entry, as the king's moves of two files.
- The pawns not pinned move together: one entry per step (an advance of one square, of two, a capture towards each side), its destinations found by shifting the set of pawns, each move's origin found back from its destination by the step. A pinned pawn has an entry of its own. An entry reaching the last rank is marked as promoting, each destination standing for four moves (queen, rook, bishop, knight); an en passant capture has an entry of its own, its one destination the square the pawn passes over.
- It holds at most 23 entries. A side has at most 16 pieces (decision 0003): each piece other than a pawn and each pinned pawn takes one entry; the unpinned pawns take at most 7 together (an advance of one square and a capture on each side, each split into a promoting entry and another, and an advance of two squares, which never promotes) and at most 4 each; the en passant captures at most 2. With `free` unpinned pawns that is at most 16 − free + min(7, 4 × free) + 2, largest, 23, at two. Every entry is 16 bytes; the list keeps the board the moves are played on, so that a move's captured role is read when the move is built.
- Its length is the sum of the entries' popcounts, four times for a promoting entry: counting moves builds none.
- A `Move` is built when the list is iterated, by value, by `get` or by `contains`; the list no longer reads as a slice of moves.
- The bound of 321 moves of decision 0005 still bounds the length; no storage depends on it.

## Consequences

- The list takes 440 bytes of stack instead of 1,288, and is `Copy`.
- `MoveList` no longer dereferences to `[Move]`: a caller iterates it, or calls `len`, `get` or `contains`. The iteration order stays unspecified.
- The idea comes from jordanbray/chess (MIT, `crates/lucena/NOTICE.md`); no code is copied.
