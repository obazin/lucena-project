//! Chess rules for standard chess: board representation, legal move generation, FEN, SAN and UCI notation, and Zobrist hashing.
//!
//! judith is MIT-licensed, so that any program can depend on it whatever its own licence. What it covers is listed in `docs/scope.md` and how it is built in `docs/design.md`, at the root of the repository.

mod attacks;
mod bitboard;
mod board;
mod color;
mod material;
mod piece;
#[cfg(test)]
mod random;
mod role;
mod square;

pub use bitboard::{Bitboard, Squares};
pub use board::Board;
pub use color::Color;
pub use material::Material;
pub use piece::Piece;
pub use role::Role;
pub use square::{File, ParseSquareError, Rank, Square};
