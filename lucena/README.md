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
- **Legal moves only**, generated with check and pin masks into a list on the stack; `play` checks a move, `play_unchecked` trusts it.
- **Notation read strictly or leniently**: `from_fen` and `San::parse` hold to the standards, their `_lenient` forms read what real files contain.
- **Errors, never panics, on input**: each parser returns a typed error.
- **Material compared**: `Board::material` counts each side's pieces, and rules out the materials a game cannot lead to, or hardly can.
- **Strategic features**, with the feature `strategy`, which is off by default: open and semi-open files, passed and isolated pawns, weak squares and potential outposts, as methods of `Board` that allocate nothing. They name what players see, not rules: their definitions may still change while the rest of the API is held to its promises (`lucena/docs/decisions/0019-strategic-features-are-a-feature-of-lucena.md`).
- **Frozen outputs**: the Zobrist hash and the text of the writers do not change once released (`.claude/rules/frozen-values.md`).

It takes 0.80 times shakmaty's time on the starting position's perft and 0.61 times to convert SAN; `lucena/docs/performance.md` has every figure and how it is measured.

## Documentation

| Document | What it holds |
|---|---|
| `lucena/docs/scope.md` | What lucena provides, and what it leaves out |
| `lucena/docs/design.md` | The architecture and the choices behind it |
| `lucena/docs/roadmap.md` | The milestones |
| `lucena/docs/decisions/` | The decisions that shape lucena, one file each |
| `lucena/docs/performance.md` | How speed is measured, and the figures |
| `lucena/docs/releasing.md` | How a release is made, and what it freezes |
| `lucena/CHANGELOG.md` | The changes of each version |
| `lucena/NOTICE.md` | The projects lucena takes ideas or code from |

## Licence

MIT, see `LICENSE`.
