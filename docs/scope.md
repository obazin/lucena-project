# Scope

## What judith provides

The capabilities below bound judith's public API: an item outside them is proposed to the user before it is added (`.claude/rules/api.md`). Names are judith's own, in full words.

**Squares and sets.** Colours, roles (pawn to king), pieces; squares, files and ranks, with their named constants, offsets and conversions; bitboards with the usual constants (empty, full, a file, a rank, each half of the board), membership, iteration over their squares, collection from squares and the bit operators.

**The board.** The empty board and the starting arrangement; placing and removing pieces, any arrangement accepted; the piece on a square, the squares of a colour, of a role, of a piece, all occupied squares, and the material of each side.

**Positions.** The starting position; a position from a FEN or from a setup, validated (one king each, no pawn on a back rank, at most 16 pieces and 8 pawns a side and no more promoted pieces than missing pawns, castling rights and en passant square consistent with the board, the side not to move not in check, at most two checkers; `docs/decisions/0003-validation-bounds-piece-counts-and-checkers.md`), or leniently, dropping the castling rights and en passant square the board contradicts; back to a setup; the side to move, castling rights, en passant square, halfmove clock and fullmove number; the en passant square only when a capture there is legal; the legal moves; playing a move, checked or unchecked; check and the pieces giving it, checkmate, stalemate, insufficient material, the fifty-move claim and the seventy-five-move rule, and the outcome decided from them (`docs/decisions/0006-the-outcome-is-decided-from-the-position-alone.md`).

**Moves.** Origin, destination, role, promotion, capture, castling and en passant.

**Notation.** FEN and EPD, read and written as the PGN standard defines them (`docs/decisions/0002-fen-and-epd-follow-the-pgn-standard.md`), the en passant square written whenever the last move was a two-square pawn advance; the operations of an EPD record kept and written back as read, its clocks taken from `hmvc` and `fmvn` (`docs/decisions/0004-epd-operations-are-kept-as-read.md`); a strict reading to the letter of the standard, and a lenient one that also accepts loose spaces and tabs, in FEN missing counters and a fullmove number of 0 too, and drops the castling rights and en passant square the board contradicts. UCI moves, read and written, castling as the king's two-square move, and converted to a legal move of a position. SAN, read and written with its check or mate suffix, converted to a legal move with an error when none or several match: a strict reading to the letter of the PGN standard, and a lenient one that also accepts castling with zeros, a promotion without `=` or in lowercase, and a pawn's capture without `x`, written back in the standard's form (`docs/decisions/0008-san-is-read-strictly-or-leniently.md`).

**Hashing.** A 64-bit Zobrist hash of a position on the PolyGlot key table, the en passant square counted only when a capture is legal and the clocks not counted (`docs/decisions/0009-the-zobrist-hash-is-polyglot-s-with-a-legal-en-passant.md`): a value read as its number or as its 8 big-endian bytes, built back from either, and written in hexadecimal as the PolyGlot format writes its keys.

**PGN reading** (`judith-pgn`). Reading games one after the other from a byte slice, in place and without allocating, a byte-order mark skipped and the lines a `%` escapes left out, calling a visitor for the start of the tags, each tag (name and raw value), the start of the movetext, each move as SAN with its suffix, each NAG, the annotation glyphs such as `!?` given as theirs, each comment (raw), each variation and its end, the result, and the end of the game; the visitor skips the movetext, a variation or the rest of a game, or stops it; each fault is reported to the visitor with its offset in the input, and the reading goes on (`docs/decisions/0010-pgn-is-read-from-a-byte-slice-leniently-errors-reported-to-the-visitor.md`).

## What judith leaves out

Variants, Chess960 castling and FEN, Syzygy tablebase probing, engines and search, PGN writing, and public attack tables or other representation details.
