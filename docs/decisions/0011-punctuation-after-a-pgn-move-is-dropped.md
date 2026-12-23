# 0011: Punctuation after a PGN move is dropped

Date: 2026-12-23. Status: accepted. Extends decision 0010, whose lenient reading of moves it widens; the rest of 0010 stands.

## Context

The movetext of an annotated game is often typed as prose, and carries two slips the PGN standard does not allow: the punctuation of a sentence glued to a move, `12. Qxe5.` or `31... Rea7,`, and a check sign set apart from its move, `9... Bb4 +`. Under decision 0010 each is a word that is no SAN, so a fault. The first loses a move that is there to read. The second loses nothing, but the replayer cannot tell a refused word from a lost move, so it stops playing the main line at a sign that names no move.

Neither slip leaves a doubt about the move: no SAN ends with `.` or `,`, and a `+` or a `#` alone is no move, no result and no NAG. The check sign carries no information of its own either, since the position says whether the move checks, and converting a SAN never looks at its suffix (decision 0008).

## Decision

- One `.` or `,` ending a word that holds a move is dropped, after its annotation glyph or its `e.p.` too: `Nf3.`, `Nf3!,` and `exd6e.p.,` are read as `Nf3`, `Nf3!` and `exd6`. The bytes given to `Visitor::san` leave it out, as they do the glyph.
- A `+` or a `#` standing alone is dropped, its punctuation with it, as `e.p.` standing alone is; a glyph glued to it is given as its NAG. The move before it, already handed to the visitor, keeps the suffix it was written with, none.
- Nothing else is dropped. A second mark (`Nf3..`), a mark before the glyph (`Nf3.!`), a comma alone or after a move number alone (`12,`), two check signs (`++`) and prose outside a comment stay faults.
- `San::parse_lenient` is unchanged and refuses both: they belong to the text around the move, which a PGN reader splits off.

## Consequences

- A main line is replayed past these slips, and the moves of a variation before a full stop or a comma are read.
- A program is not told of them: one that checks a file against the standard compares the bytes of the input itself.
- A program that shows a SAN as read shows no check sign for a move whose sign stood apart; `San::from_move` writes it from the position.
