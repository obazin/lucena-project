# lucena

Chess rules for standard chess, in Rust: the board as bitboards, validated positions, legal move generation, play and the outcome of a game, FEN, EPD, SAN and UCI notation, and the PolyGlot Zobrist hash. MIT-licensed, with no dependency.

Its licence lets any program depend on it, whatever its own licence. It covers standard chess only: no variants and no Chess960.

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

- **Positions that are always legal to play from.** A `Setup` is what a FEN says; a `Position` is a setup that passed the checks, so the rest of the API never meets a board with two kings of one colour.
- **Legal moves only**, generated with check and pin masks into a list on the stack: all of them, those from chosen squares to chosen squares (`legal_moves_within`), or the captures (`legal_captures`), each generated without the others; the moves of one square are also given without a list, as its set of destinations (`legal_moves_from`), and each legal move is also given to a function that may stop, without a list (`try_for_each_legal_move`); `has_legal_move` says whether there is one, and stops at the first; `play` checks a move, `play_unchecked` trusts it.
- **Notation read strictly or leniently**: `from_fen` and `San::parse` hold to the standards, their `_lenient` forms read what real files contain.
- **SAN with or without its sign**: `San::from_move` writes the `+` or `#`; `San::from_move_without_suffix` leaves it out and does not play the move, and `Suffix::of` gives it from the position after.
- **Errors, never panics, on input**: each parser returns a typed error.
- **Material compared**: `Board::material` counts each side's pieces, and rules out the materials a game cannot lead to, or hardly can.
- **Strategic features**, with the feature `strategy`, which is off by default: open and semi-open files, passed and isolated pawns, weak squares and potential outposts, as methods of `Board` that allocate nothing. They name what players see, not rules: their definitions may still change while the rest of the API is held to its promises (`docs/decisions/0019-strategic-features-are-a-feature-of-lucena.md`).
- **Frozen outputs**: the Zobrist hash and the text of the writers do not change once released (`.claude/rules/frozen-values.md`).

It takes 0.81 times shakmaty's time on the starting position's perft and 0.61 times to convert SAN; `docs/performance.md` has every figure and how it is measured.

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
