# 0002: FEN and EPD follow the PGN standard

Date: 2026-12-21. Status: accepted.

## Context

FEN and EPD are defined by the PGN standard, sections 16.1 and 16.2. Programs that write them depart from it in two ways that matter to lucena. Many write the en passant square only when a pawn can actually capture there, where the standard writes it after every two-square pawn advance: "An en passant target square is given if and only if the last move was a pawn advance of two squares. Therefore, an en passant target square field may have a square name even if there is no pawn of the opposing side that may immediately execute the en passant capture" (section 16.1.3.4). And many write FEN loosely: extra blanks, the two counters left out, a fullmove number of 0. `lucena/docs/scope.md` wrote the en passant square only when a capture is legal, which is the first departure, and needs legal move generation to decide.

## Decision

- lucena reads and writes FEN and EPD as the standard defines them. Its writers' output is the standard's, so that two programs following the standard agree on the text of a position, byte for byte.
- The en passant square is kept whenever it is consistent with the board, and written whenever it is held, whether or not a pawn can capture there. A setup holds one on rank 3 or 6 only, the ranks FEN can write, so every setup writes a FEN that reads back equal.
- Strict reading (`Setup::from_fen`) accepts exactly the standard's syntax: six fields separated by single spaces, nothing before or after, each field as section 16.1.3 states it. It returns the first wrong field.
- Lenient reading (`Setup::from_fen_lenient`) also accepts spaces and tabs before, between and after the fields, four or five fields (a missing halfmove clock read as 0, a missing fullmove number as 1), and a fullmove number of 0, read as 1. It repairs nothing else in the text. Castling rights and an en passant square that the board contradicts are dropped when a position is built leniently from the setup, not by the reader.

## Consequences

- Writing a FEN needs no legal move generation; a FEN that lucena wrote, read and written back, is unchanged. A counter written with leading zeros, which the standard does not forbid, is read and written without them.
- Whether an en passant capture is legal is a question for move generation, milestone 3 (`lucena/docs/roadmap.md`).
- The en passant rule of the Zobrist hash is not changed by this decision: `lucena/docs/scope.md` states it, and the PolyGlot reference hashes check it when the hash is built, milestone 5.
- A program that needs FEN in the legal-capture form derives it from a position's legal moves; lucena's writers do not offer it.
