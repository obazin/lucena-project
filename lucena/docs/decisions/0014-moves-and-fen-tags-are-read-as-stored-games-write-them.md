# 0014: Moves and FEN tags are read as stored games write them

Date: 2026-12-30. Status: accepted.

## Context

lucena reads SAN and FEN close to their standards, leniently for what programs commonly write (decisions 0002 and 0008), and the PGN reader reports any other word of a movetext as a fault (decision 0010). Collections of games written by hand or by older programs also hold pawn moves written with their letter or their origin (`Pe4`, `e2e4`, `e4xd5`), an advance written as a capture (`exe4`), the null move as `Z0`, and `FEN` tags with fields missing, joined by `_`, or with castling rights in another order or named by the file of their rook. A program that replays such games needs one reading of them, the same wherever it replays.

## Decision

- `edwards` reads them, beside its reader and without changing it: `read_word` for a word, `read_refused_word` for the word a fault of the reader points to, `read_fen_tag` for the value of a `FEN` tag.
- A word gives a `Word`: a `WrittenMove`, or a null move, which is never legal. A written move keeps what the word says beyond SAN, the rank a pawn starts from and a capture sign on an advance, and converts to the legal move of a position with the sign checked or ignored. An origin the move does not start from is illegal.
- A `FEN` tag missing fields after its placement is White to move, without castling rights or en passant square, with new counters. Castling rights named by the file of their rook are those of the standard squares; this is no reading of Chess960, which lucena leaves out. The position is built strictly: one that contradicts its castling rights or its en passant square is refused, never repaired.
- lucena's own readers do not change: these spellings are those of stored games, not of FEN or SAN.

## Consequences

- A visitor plays the words the reader refuses by reading them at the offset of the fault.
- The reading of a word allocates for a pawn's capture written with its origin; it is no hot path, since the reader's own path takes every word SAN covers.
- A program copying a `FEN` tag into a line of another protocol reads it with lucena's readers instead: this one accepts line breaks between fields.
