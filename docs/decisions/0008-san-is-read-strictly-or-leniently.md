# 0008: SAN is read strictly or leniently

Date: 2026-12-21. Status: accepted.

## Context

The PGN standard defines SAN in section 8.2.3: a piece's uppercase letter and none for a pawn, the origin's file, rank or square written only when two pieces of the same role could reach the destination (8.2.3.4), `x` for a capture and a pawn's capture written with its origin file, `=` and the role's letter for a promotion, `O-O` and `O-O-O` for castling with capital letters O, and `+` or `#` after a move that checks or mates (8.2.3.5). Real games depart from it: castling written with zeros, a promotion without `=` or in lowercase, a pawn's capture without `x`, a missing or wrong capture marker, a suffix that is missing or wrong, annotations such as `!` or `?` attached to the move, `e.p.` after an en passant capture. A reader that refuses them cannot replay those games; one that accepts them silently cannot say whether a text is standard SAN.

## Decision

- `San::parse` reads the standard's SAN exactly: at most seven bytes (8.2.3.6), a piece's move with an origin written as nothing, a file, a rank or a square, a pawn's capture with `x` and its file, one next to the destination's, a promotion as `=Q`, `=R`, `=B` or `=N` on the first or last rank, `O-O` or `O-O-O`, then at most one `+` or `#`.
- `San::parse_lenient` also reads castling with zeros (`0-0`, `0-0-0`), a promotion without `=` or with a lowercase letter (`e8Q`, `e8=q`, `e8q`), a lowercase `b` after the destination being a promotion to a bishop and never a file, and a pawn's capture without `x` (`ed5`). Nothing else.
- Both readers refuse annotations (`!`, `?`, `!!`, `!?`, `?!`, `??`) and `e.p.`: they are not part of the move, and splitting them off is the work of a PGN reader. Both read an origin written where none is needed, such as `Ngf3` or `Ng1f3`: the text is valid SAN, and the disambiguation still names the piece.
- Both refuse the null move `--` with an error of its own: lucena's moves are moves of a piece.
- A SAN is written in the standard's form whatever reader read it: `0-0` as `O-O`, `e8q` as `e8=Q`, `ed5` as `exd5`, an origin as written.
- Converting a SAN to a move of a position never checks its suffix, which is kept as read: a missing or wrong `+` or `#` names the same move. Strict conversion requires `x` exactly when the move captures, en passant included; lenient conversion ignores a missing or extra `x`. Both require a promotion to be named when a pawn reaches the last rank (FIDE Laws, Article 3.7.5), count only legal moves when deciding whether a SAN is ambiguous, and never read `Kg1` as castling.

## Consequences

- A program that only accepts standard SAN uses `San::parse` and strict conversion; a program replaying games found in the wild uses `San::parse_lenient` and lenient conversion, and gets the standard's text back from `Display`.
- A game whose SAN carries annotations or `e.p.` is read through a PGN reader, which separates them before the SAN is read.
- A SAN missing its promotion (`e8`) is refused rather than read as a queen: the choice of piece is part of the move.
