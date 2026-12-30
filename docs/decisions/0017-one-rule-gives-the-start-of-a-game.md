# 0017: One rule gives the start of a game

Date: 2026-12-30. Status: accepted.

## Context

Two parts of `edwards` start a game from its tags: `Replay`, and the main line of a game (`GameStart::of_game`). A game with two `FEN` tags, a tag name in lower case, a `Variant` tag naming `From Position` or a broken tag before its `FEN` tag must not start from one position in the first and from another in the second: a program that replays a game and stores the hash of its main line would hold two different games.

## Decision

- One module, `crates/edwards/src/start_tags.rs`, holds the rule, and both follow it. The first `FEN` tag that is not blank gives the start. One `Variant` tag naming a game other than standard chess refuses the game, whatever the others say; `Standard`, `Chess`, `Normal` and `From Position` are standard chess, as is a blank value. Names are compared without case, and the blanks around a value are no part of it.
- The main line reads tag pairs with the reader's own reading of them, its recovery after a broken tag included. Where a tag may hide something of the start or of the moves, a `FEN` tag left open or a value that takes the tag after it, the main line gives an error and no text (`crates/edwards/docs/main-line.md` lists them); `Replay` goes on as the reader does, reporting a fault to its handler, which decides.
- How each then reads the value stays its own. `Replay` repairs a `FEN` that contradicts its castling rights or its en passant square (`Position::from_fen_lenient`), so that a game can be shown; the main line refuses it (decision 0014), since a text is stored and a repair could change it.

## Consequences

- A game that has a text, given as the reader cuts it, starts from the same position in `Replay` when `Replay` plays it: a test and a fuzz target compare them. `Replay` may still refuse it, for a `FEN` written loosely (decision 0014).
- A text is never given from a start in doubt.
