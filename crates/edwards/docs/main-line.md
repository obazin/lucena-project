# The main line of a game, and its hash

Implementation: `crates/edwards/src/main_line.rs` and the modules of `crates/edwards/src/main_line/`, behind the feature `line-hash` of edwards. Conformance suite: `crates/edwards/tests/fixtures/main_line_cases.json`.

The main line of a game is the sequence of moves it was played with, from its start. edwards writes it as one line of text, and hashes that text. Copies of the same game from different sources, written with different notations, comments, variations, clocks or results, give the same text and the same hash.

This document defines the text and the hash completely: a program that stores one can rely on it, and any implementation of it, whatever its move generator, must pass the conformance suite. What a program uses the hash for, the prefix it gives and how many bytes it keeps are that program's choices, and are not written here.

## The start of the game

The start is given by the caller, as a `GameStart`: the standard starting position, or a position given as a FEN. The functions never read it from the game.

`GameStart::of_game` reads it from the tags of a PGN game:

- a `Variant` tag naming a game other than standard chess is an error, whatever the other tags say: the moves are read with the rules of standard chess alone. `Standard`, `Chess`, `Normal` and `From Position` are standard chess, as is a blank value or no such tag;
- the first `FEN` tag that is not blank gives the start; a game without one starts from the standard position; `SetUp` is not consulted;
- a `FEN` tag that cannot be read, or whose position is not legal, is an error.

The names of tags and of variants are compared without case, and the blanks around a value are no part of it. `Replay` starts a game by the same rule.

A tag pair is `[`, a name, a value between quotes and `]`, with spaces or tabs between them or none, as the reader of edwards reads it: the name is a letter then letters, digits and `_+#=:-`; the value ends at the first quote followed by the `]`, so it may hold quotes; a backslash takes the byte after it as it is; and a value open at the end of its line ends at the first quote after it, which the `]` must follow, before any blank line or line starting with `[`.

A tag that may hide the start or a move leaves the game without a start, an error of its own:

- a tag pair whose value holds both a quote and a square bracket, since a value left open or ending in a backslash takes what comes after its tag, up to the end of another;
- a tag named `FEN` or `Variant` but for what is no letter, such as `[FEN: "…"]` or `[F.E.N. "…"]`;
- a tag that is no tag pair, unless it is passed over. It is when it stands on one line, does not name `FEN` or `Variant`, is followed by another tag pair or holds a quote and ends with its `]`, and holds no other bracket but a `]` right before its quote: `[Site.2 "x"]`, `[Black] "b"]` and `[Site "x]` before another tag. Its line ends with a line feed, as for the reader, so the last tag before the moves is not passed over where a carriage return alone ends the lines;
- a tag after a comment;
- a tag that opens the line after one where text follows a tag.

`GameStart::from_fen` reads a FEN as games write it: fields separated by whitespace or `_`; after the placement, a missing field is White to move, no castling right, no en passant square; castling rights in any order, or by the file of their rook (`HAha`). The counters are read and play no part.

A FEN whose first four fields, once read, are those of the standard position (`rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq -`) is the standard start.

## Text

- From the standard start: the moves of the main line, each written in UCI notation, lowercase, separated by single spaces, with no leading or trailing space.
- From any other start: the first four FEN fields of the start position (placement, side to move, castling rights as `KQkq` in that order, en passant square), a space, then the moves as above. The en passant square is given only when a capture there is legal, and is `-` otherwise.

Castling is the king's two-square move (`e1g1`, `e1c1`, `e8g8`, `e8c8`), never king takes rook. A promotion adds a lowercase piece letter (`e7e8q`). Variations, comments, NAGs, clocks, move numbers and the result are not part of the text.

The start is part of the text so that the same moves played from two positions never give the same hash. The first field of a FEN holds a `/`, which no move does, so a text says by itself whether it begins with a position.

A game has no text when:

- it has no moves (a forfeit, an unplayed game);
- its main line does not replay: an illegal move, an ambiguous move, a null move (`--`, `Z0`), a drop, or a token that is not part of PGN movetext (see Reading the movetext).

The reason, and the ply where the main line stopped, counted from 1 at the first move of the game, are reported (`MainLineError`).

## Hash

`main_line_hash(prefix, start, game)` is the SHA-256 of the bytes of `prefix` followed by the text, all 32 bytes:

```sh
printf '%s' 'example-v1:e2e4 e7e5' | sha256sum
```

The prefix is the caller's. It says what the hash is for and in which version, so that two uses of a main line never share a value; edwards holds no prefix of its own and gives none by default.

## Reading the movetext

The movetext is everything after the tag pairs (a blank line between them is not required). Every token is accounted for, so that a text is never given for a move list with a move missing:

- skipped: `{…}` comments, `;` comments to the end of the line (a bare carriage return ends a line too), lines starting with `%` (also inside variations), variations `(…)` at any depth (with the comments inside them), NAGs `$n`, annotation marks made of `!`, `?`, `+` and `#`, evaluation signs written as text (`+-`, `-+`, `+--`, `--+`, `+/-`, `-/+`, `+/=`, `=/+`, `+=`, `=+`, `=`, `∞`, `=/∞`, `∞/=`, `±`, `∓`, `⩲`, `⩱`, `+-+`, `-+-`, with en dashes and minus signs read as hyphens; `--` stays a null move), move numbers (`12.`, `12...`, `12…`, also glued to the move: `12.e4`), lone dots (`...`, the `.` of `1 . e4`), and `e.p.`;
- the first result token (`1-0`, `0-1`, `1/2-1/2`, `½-½`, `*`) ends the main line; what follows it is ignored;
- every other token must be a move. Anything else (an unterminated comment or variation, a stray `)`, text such as `TN`) means no text.

## Reading a move

Accepted spellings, beyond standard SAN:

- castling written with zeros: `0-0`, `0-0-0`;
- check, mate and annotation marks after the move: `Bb5+`, `Qh4#`, `Nf3!?`;
- en passant marked `e.p.`, separately or glued (`exd6 e.p.`, `exd6e.p.`);
- a promotion without `=`, or to a piece in lower case: `bxa8Q`, `e8q`;
- a pawn move with its letter or its origin: `Pe4`, `e2e4`, `e4xd5`; an origin the pawn does not start from makes the move illegal;
- unnecessary disambiguation: `Ngf3` when only one knight can go to f3;
- a capture written without `x` (`Bc6`, `dc6`) or a non-capture written with one (`Nxf3`, `exe4`): tried only when the move as written matches no legal move, and accepted only when exactly one legal move matches once the capture sign is ignored. A pawn capture must still name the file it comes from: `d5` is never read as `exd5`.

A pawn move that names its origin twice (`eexd5`, `e4exd5`), or an advance after its file alone (`ee5`), is no move: it is a slip whose meaning is in doubt.

A move matching several legal moves, or none, stops the replay: an ambiguous move is never guessed. A move that replays unambiguously always gives the same UCI move, so accepting more spellings later can only give a text to games that had none, never change an existing text.

## What it identifies

A sequence of moves from a position, not a game. Two copies with the same text have exactly the same moves from the same start. One move more, one less or one different gives another text. Different real games can share a text (short draws, repetition lines, a board feed copied into another round), so a program that identifies real games needs more than the main line: the players and the date, for example.

## Independence from the move generator

The text depends only on the rules of chess and on this document, not on the internals of the move generator (in particular not on Zobrist constants). Any implementation, whatever its move generator, must pass the conformance suite.

## Stability

A text or a hash that this definition gives never changes: a different definition would be other functions, beside these. A later version of edwards may read a spelling or a start position it refused, which gives a text to a game that had none; a program for which that matters checks it when it moves to that version.

## Test vectors

| Prefix | Text | SHA-256 |
|---|---|---|
| none | `e2e4` | `3e8db43daed3851a47f554fccba99f80a01e9e8071ac5d9b3d81084761371467` |
| none | `e2e4 e7e5 g1f3 b8c6 f1b5` | `09cd8a667eb787f762146b446999dd3f80b142a27f8265b92240bec52f153365` |
| none | `f2f3 e7e5 g2g4 d8h4` | `c778c569b3e5aabdadda08beb972f2bd28795626b375a4866955c349e209f3f5` |
| none | `e2e4 e7e5 g1f3 b8c6 f1c4 g8f6 e1g1` | `c31eca22a4916d1a8b0b286df5a910e5019ab28e8f486b6a2ec77262333d8d1b` |
| none | `4k3/8/8/8/8/8/8/4K3 w - - e1e2` | `704da41e2c608ac871e8a9e3d7b4f1647378ea55b79fd9f1cefdbcfbc0ce63bb` |
| `example-v1:` | `e2e4 e7e5` | `a11533d8f053be47ac6e2b241e9d32c78b4bb3eaa1feb9f3165ee7c908a6d18d` |
| `example-v1:` | `4k3/8/8/8/8/8/8/4K3 w - - e1e2` | `e575bd4d6b52f8acaee771017923b78519ef7adc34eb7eed2255d0140adf5a5a` |

The conformance suite has 102 cases: a PGN game with its expected text and the SHA-256 of that text without a prefix, or its expected error and ply. The hashes were computed with `sha256sum`, independently of the implementation.
