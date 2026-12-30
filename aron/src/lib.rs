//! Strategic features of a chess position, read from lucena's board: the files, the pawn structure, the squares a side can no longer defend, and the material.
//!
//! lucena states the rules; this crate names what players see in a position. Each feature is a method that a trait adds to one of lucena's types: [`StrategicalCharacteristics`] to a board, [`MaterialCount`] to a position or its material, [`OccupationMinMax`] to a position, and [`SquareZoning`], [`ColorZoning`], [`MinMax`] and [`BitboardOptionChain`] to squares, colours and bitboards, the geometry the others are built on. Every feature depends on the arrangement of the pieces alone, and nothing is allocated.
//!
//! ```
//! use aron::StrategicalCharacteristics;
//! use lucena::{Color, File, Position, Square};
//!
//! // Sveshnikov Sicilian: Black has given up the d5 square.
//! let position = Position::from_fen("r1bqkb1r/pp1p1ppp/2n2n2/1N2p3/4P3/2N5/PPP2PPP/R1BQKB1R b KQkq - 1 6")?;
//! assert!(position.board().is_weak_square(Square::D5, Color::Black));
//! assert!(position.board().is_semi_open_file(File::C, Color::Black));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod geometry;
mod material;
mod strategy;

pub use geometry::{BitboardOptionChain, ColorZoning, MinMax, OccupationMinMax, SquareZoning};
pub use material::MaterialCount;
pub use strategy::StrategicalCharacteristics;

/// The position of a test's FEN.
#[cfg(test)]
fn position(fen: &str) -> lucena::Position {
    lucena::Position::from_fen_lenient(fen).unwrap()
}

/// The examples of `aron/README.md`, run as doc tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExamples;
