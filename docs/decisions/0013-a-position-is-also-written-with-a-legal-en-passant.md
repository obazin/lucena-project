# 0013: A position is also written with a legal en passant

Date: 2026-12-27. Status: accepted. Supersedes the last consequence of decision 0002, that judith's writers do not offer FEN in the legal-capture form; the rest of 0002 stands for the writers of the standard form and for the readers.

## Context

The PGN standard writes the en passant square after every two-square pawn advance, whether or not a pawn can capture there (section 16.1.3.4), and judith's writers follow it (decision 0002). Many programs write the square only when a capture is possible. In the standard's form, two positions the FIDE Laws count as the same (Article 9.2.3) can have different texts, apart only by a square no pawn can use, while their Zobrist hashes are equal (decision 0009). The legal form can be built from `Position::legal_en_passant_square` and `Setup::set_en_passant_square`, but each program then repeats the code, and handles an error that cannot occur.

## Decision

- `Position::fen_with_legal_en_passant` and `Position::epd_with_legal_en_passant` write what `Position::fen` and `Position::epd` write, except the en passant field: the square when a pawn of the side to move can take there legally (`Position::legal_en_passant_square`), `-` otherwise.
- Legal is meant by the Laws (Articles 3.7.4.1 and 3.9): a pawn beside the pushed pawn is not enough when its capture would leave its king in check. The rule is the one of the Zobrist hash.
- Only a position offers it. A setup is not validated, so whether a capture there is legal is not defined, and an EPD record is written back as read (decision 0004).
- The standard's form stays the default, under the short names, and its text does not change. Reading does not change either: no reader drops an en passant square because no capture there is legal.

## Consequences

- Two positions with the same board, side to move, castling rights and legal en passant square have the same EPD in this form, whatever the last move was.
- The text reads back to the position, less an en passant square no pawn can use: its legal moves and its Zobrist hash are the same, but it is not always equal to the position written.
- Writing it costs a legality check of the en passant capture when the position holds an en passant square.
- Its text is a frozen value once released, as the standard form's is (`.claude/rules/frozen-values.md`).
