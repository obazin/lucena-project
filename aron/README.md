# aron

Strategic features of a chess position, in Rust, read from `lucena`'s board: the files, the pawn structure, the squares a side can no longer defend, and the material. lucena states the rules; this crate names what players see in a position. MIT-licensed, not published yet.

## Example

```rust
use aron::StrategicalCharacteristics;
use lucena::{Color, File, Position, Square};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Sveshnikov Sicilian: Black has given up the d5 square.
    let position = Position::from_fen("r1bqkb1r/pp1p1ppp/2n2n2/1N2p3/4P3/2N5/PPP2PPP/R1BQKB1R b KQkq - 1 6")?;
    assert!(position.board().is_weak_square(Square::D5, Color::Black));
    assert!(position.board().is_semi_open_file(File::C, Color::Black));
    Ok(())
}
```

## What it provides

Each feature is a method that a trait adds to one of lucena's types. Every feature depends on the arrangement of the pieces alone, and nothing is allocated.

- **`StrategicalCharacteristics`**, on a board: open and semi-open files, passed and isolated pawns, weak squares, outposts, the squares a pawn controls.
- **`MaterialCount`**, on a position or its material: the count of each side's pieces.
- **`SquareZoning`, `ColorZoning`, `MinMax`, `OccupationMinMax` and `BitboardOptionChain`**: the geometry the others are built on.

## Licence

MIT, see `LICENSE`.
