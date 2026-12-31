# lucena

The rules of standard chess for Rust programs, in one crate with no dependency, no `unsafe` and an MIT licence.

Every chess program needs the same questions answered. Which moves are legal? What does this one lead to? Is the game over? How is it written? lucena answers them, and holds to one idea: **a `Position` is always legal to play from**. What is wrong with a FEN is found once, at the door, and the rest of the API never meets a board without a king.

It reads and writes FEN, EPD, SAN and UCI, and keeps the PolyGlot Zobrist hash of each position. Variants and Chess960 are left out.

## Example

```rust
use lucena::{Position, San, Uci};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut position = Position::starting();
    for text in ["e4", "e5", "Nf3"] {
        let chess_move = San::parse(text)?.to_move(&position)?;
        position = position.play(chess_move)?;
    }
    assert_eq!(position.fen().to_string(), "rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2");

    // Every legal move, here Black's, and one of them from an engine's notation.
    assert_eq!(position.legal_moves().len(), 29);
    let reply = Uci::parse("b8c6")?.to_move(&position)?;
    assert_eq!(San::from_move(&position, reply).to_string(), "Nc6");

    // The hash of the position, PolyGlot's, kept as moves are played.
    let after = position.play(reply)?;
    assert_ne!(after.zobrist(), position.zobrist());
    Ok(())
}
```

## What it provides

Ask for exactly what you need: each question has its function, which does not generate the moves you did not ask for.

- **Positions that are always legal to play from.** A `Setup` is what a FEN says; a `Position` is a setup that passed the checks, so the rest of the API never meets a board with two kings of one colour.
- **Legal moves, whole or in part**, generated with check and pin masks, never tried and taken back:

  | You want | You ask |
  |---|---|
  | all of them, to count, walk and keep | `legal_moves` |
  | each one as it is found, with no list | `try_for_each_legal_move` |
  | those of one square, as a set of destinations | `legal_moves_from` |
  | those from some squares to some others | `legal_moves_within` |
  | the captures | `legal_captures` |
  | whether there is one | `has_legal_move` |

- **Moves played checked or trusted**: `play` refuses an illegal move, `play_unchecked` takes your word for it.
- **Notation read strictly or leniently**: `from_fen` and `San::parse` hold to the standards, their `_lenient` forms read what real files contain.
- **SAN with or without its sign**: `San::from_move` writes the `+` or `#`; `San::from_move_without_suffix` leaves it out and does not play the move, and `Suffix::of` gives it from the position after.
- **Errors, never panics, on input**: each parser returns a typed error.
- **Material compared**: `Board::material` counts each side's pieces, and rules out the materials a game cannot lead to, or hardly can.
- **Strategic features**, with the feature `strategy`, which is off by default: open and semi-open files, passed and isolated pawns, weak squares and potential outposts, as methods of `Board` that allocate nothing. They name what players see, not rules: their definitions may still change while the rest of the API is held to its promises (`docs/decisions/0019-strategic-features-are-a-feature-of-lucena.md`).
- **Frozen outputs**: the Zobrist hash and the text of the writers do not change once released (`.claude/rules/frozen-values.md`).

## How fast it is

On an AMD Ryzen 7 7840HS, whether a position has a legal move takes 5.5 ns, the moves of one square 15 ns, and a move checked and played 22 ns. Against shakmaty that is 0.04, 0.08 and 0.70 of the time; against cozy-chess, the fastest of the libraries measured at handing over moves, 1.33, 1.19 and 0.91. [The performance page](../../docs/performance.md) has every figure and how it is measured.

## What it is responsible for

lucena answers what the rules say of a position: which moves are legal, what a move leads to, whether the game is over, and how positions and moves are written. It is the only crate of the workspace that knows them, and `edwards` and `luigi` ask it.

It leaves to others what needs more than a position: the history of a game, so repetition; files, games and PGN (`edwards`, `luigi`); search and evaluation. Variants and Chess960 are left out for good.

## Architecture

```text
Square, Piece, Bitboard     small Copy values
        Board               where the pieces are, any arrangement
        Setup               what a FEN says, not yet checked
        Position            a setup that passed the checks: moves, play, outcome, hash
   San, Uci, Epd, Zobrist   notations and the hash, each read and written alone
```

- **A board is a few bitboards**, and a position 104 bytes, copied when a move is played: there is no undo, and nothing is shared.
- **A position knows its checkers and pinned pieces**, found once when it is built. Legal moves are then generated directly under check and pin masks, not generated first and tried after.
- **A move list lives on the stack**, one set of destinations per piece, so counting the moves builds none.
- **Slider attacks are magic bitboards**, their tables computed at compile time: no build script, nothing to initialise.
- **The hash is kept with the position** and updated by each move.

## Choices

| Choice | Why |
|---|---|
| `Setup` and `Position` are two types | A position cannot be built wrong, so moves and play need no error for a missing king ([0003](../../docs/decisions/0003-validation-bounds-piece-counts-and-checkers.md)) |
| Two readers for each notation, strict and lenient | A tool that checks files and one that opens them want different answers ([0008](../../docs/decisions/0008-san-is-read-strictly-or-leniently.md)) |
| The en passant square is written after every two-square advance, as the PGN standard has it, and on request only when a capture is legal | Both forms are in use, and a program that compares FENs must know which it has ([0002](../../docs/decisions/0002-fen-and-epd-follow-the-pgn-standard.md), [0013](../../docs/decisions/0013-a-position-is-also-written-with-a-legal-en-passant.md)) |
| PolyGlot's keys for the hash | They are public and have reference values to check against ([0009](../../docs/decisions/0009-the-zobrist-hash-is-polyglot-s-with-a-legal-en-passant.md)) |
| The outcome is that of the position alone | Repetition needs the game, which the caller holds ([0006](../../docs/decisions/0006-the-outcome-is-decided-from-the-position-alone.md)) |
| No dependency and no `unsafe` | Nothing to audit beside the crate itself |

[The design](../../docs/design.md) goes further, [the performance page](../../docs/performance.md) has the figures, and [the changelog](../../CHANGELOG.md) the changes of each version. The projects lucena takes ideas or data from are in [NOTICE.md](NOTICE.md).

## Licence

MIT, see `LICENSE`.
