# 0015: The main line of a game, and its hash

Date: 2026-12-30. Status: accepted.

## Context

Copies of one game come from different sources with different notations, comments, variations, clocks and results. A program that compares them needs a value that is the same for all of them and depends on the moves alone. A Zobrist hash of the final position does not do: it depends on a key table, and different games end on the same position.

## Decision

- `edwards` gives the main line of a game as text: its moves in UCI notation, after the first four FEN fields of its start when that is not the standard position. `crates/edwards/docs/main-line.md` is the definition, complete enough for another implementation, and `crates/edwards/tests/fixtures/main_line_cases.json` its conformance suite.
- It gives the SHA-256 of a prefix followed by that text. The prefix is an argument, and so is the start of the game: `edwards` holds no prefix and reads no start by itself. What the hash is for, its prefix and how many of its bytes are kept belong to the program that stores it.
- A main line that does not replay without doubt has no text: every token of the movetext is accounted for, and an ambiguous move is never guessed.
- The text is read by a reader of its own, not through the visitor: the definition fixes how every token is read, and must not move with the leniency of the general reader.
- It sits behind the feature `line-hash`, off by default, which brings `sha2`: `edwards` without it depends on lucena alone.

## Consequences

- A text or a hash the definition gives is a frozen value (`.claude/rules/frozen-values.md`): another definition would be other functions, beside these.
- The text identifies a sequence of moves from a position, not a game: different games share short lines.
- A later version may read a spelling it refused, which gives a text to a game that had none and changes no text already given.
