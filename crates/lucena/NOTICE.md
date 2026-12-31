# Notices

lucena's own code is under the MIT licence (`LICENSE`). This file lists the projects it takes ideas or code from, with their licences, as `.claude/rules/clean-room.md` requires.

| Project | Licence | What lucena takes |
|---|---|---|
| [jordanbray/chess](https://github.com/jordanbray/chess) | MIT | Design ideas: magic bitboards computed ahead of use, a small copyable board caching checkers and pinned pieces, legal-only move generation with check and pin masks, a move list on the stack holding each piece's set of destinations and counted by popcount (`docs/decisions/0007-the-move-list-holds-destination-sets.md`), the moves restricted to a set of destinations, checkers and pinned pieces found after a move from the piece moved and the sliders on the opposing king's lines. No code is copied. |
| [cozy-chess](https://github.com/analog-hors/cozy-chess) | MIT | Design ideas: the moves of a chosen set of pieces generated alone; a piece's moves as one value holding its set of destinations; whether a legal move exists, answered at the first piece that has one; the moves handed to a function as they are found, without a list; a move judged legal by itself, without generating the others of its piece, a bishop's, rook's or queen's by its lines on an empty board and the squares between its origin and its destination. No code is copied. |
| [PolyGlot book format](http://hgm.nubati.net/book_format.html), as described by H. G. Muller | The algorithm free to implement; the key table not covered by copyright, as the page states | The 781 keys of the Zobrist hash, copied as `KEYS` in `crates/lucena/src/zobrist.rs`, their layout, and the nine reference hashes its tests check (`docs/decisions/0009-the-zobrist-hash-is-polyglot-s-with-a-legal-en-passant.md`). |
