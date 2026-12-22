# 0009: The Zobrist hash is PolyGlot's, with a legal en passant

Date: 2026-12-22. Status: accepted.

## Context

A program that stores positions, detects repetitions or looks moves up in an opening book needs a short value standing for a position, equal for equal positions and different, almost always, for different ones. A Zobrist hash is the exclusive or of one random key for each feature of the position: each piece on its square, each castling right, the en passant file, the side to move. Its value depends entirely on its key table, so a hash on a table of judith's own could be checked against nothing but itself, and would match no hash stored by another program.

The PolyGlot opening book format publishes such a table and the hashes of nine reference positions (<http://hgm.nubati.net/book_format.html>). Its 781 keys are laid out as 768 for the pieces at `64 * kind + 8 * rank + file`, the kinds from black pawn (0) to white king (11), then 4 for the castling rights (White's kingside, White's queenside, Black's kingside, Black's queenside), 8 for the en passant file, and 1 for White to move. The page states that the algorithm may be freely implemented and that a table of random numbers cannot be covered by copyright. PolyGlot counts the en passant file whenever a pawn of the side to move stands beside the pawn that has just advanced two squares, whether or not the capture is legal.

The FIDE Laws (Article 9.2.2) count two positions as the same when the same pieces stand on the same squares, the same side is to move, and the possible moves are the same, castling and en passant included. A position where a pawn could capture en passant but for a pin is, by the Laws, the same as the position without the en passant square.

## Decision

- judith's hash, `Zobrist`, uses the PolyGlot key table as the page publishes it, with its layout.
- The pieces, the castling rights held and White to move are hashed as PolyGlot hashes them. The halfmove clock and the fullmove number are not hashed.
- The en passant file's key is included only when a pawn of the side to move can legally capture en passant (`Position::legal_en_passant_square`), so two positions equal under Article 9.2.2 hash equal. This departs from PolyGlot's rule only when every capture there would leave the capturing side's king in check: the pawn beside is pinned, the capture uncovers its king along the rank, or the advance uncovered a check that the capture neither removes nor blocks. In `8/8/8/KPp4r/8/8/8/4k3 w - c6 0 2`, the pawn on b5 cannot take on c6 without leaving its king on a5 to the rook on h5; in `2b1k3/8/8/3pP3/8/7K/8/8 w - d6 0 2`, d7-d5 uncovered the bishop's check on h3, which exd6 leaves in place. judith's hash omits the en passant file's key in both, PolyGlot's includes it. The nine reference hashes are the same under both rules.
- A hash is serialised as its 8 bytes in big-endian order, the order of PolyGlot's book entries, and written in hexadecimal as 16 lowercase digits.
- The definition is frozen from judith's first release (`.claude/rules/frozen-values.md`): the keys, the en passant rule and the byte order never change. A different hash is a new type beside `Zobrist`.

## Consequences

- judith's hashes are checked against the nine published PolyGlot hashes, and against any library that implements the same table with the same en passant rule.
- A position looked up in a PolyGlot book by judith's hash is found unless an en passant capture there is possible but illegal; a program needing PolyGlot's own rule there would need a second hash type.
- Positions that differ only in their clocks hash equal; a program telling them apart compares the clocks itself.
