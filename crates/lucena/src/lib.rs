//! Chess rules for standard chess: board representation, legal move generation, FEN, EPD, SAN and UCI notation, and Zobrist hashing.
//!
//! With the feature `strategy`, a [`Board`] also names the strategic features of a position: open files, passed and isolated pawns, weak squares and outposts.
//!
//! lucena is MIT-licensed, so that any program can depend on it whatever its own licence. What it covers is listed in `docs/scope.md` and how it is built in `docs/design.md`, at the root of the repository.

mod attacks;
mod bitboard;
mod board;
mod castling;
mod color;
mod epd;
mod fen;
mod generation;
mod material;
mod moves;
#[cfg(test)]
mod naive;
mod outcome;
mod piece;
mod play;
mod position;
#[cfg(test)]
mod random;
mod role;
mod san;
mod setup;
mod square;
#[cfg(feature = "strategy")]
mod strategy;
mod uci;
mod zobrist;

pub use bitboard::{Bitboard, Squares};
pub use board::Board;
pub use castling::{CastlingRights, CastlingSide};
pub use color::Color;
pub use epd::{Epd, EpdSyntaxError, Operation};
pub use fen::{FenError, FenSyntaxError};
pub use material::Material;
pub use moves::{Move, MoveList, Moves, PieceMoves, PieceMovesIterator};
pub use outcome::Outcome;
pub use piece::Piece;
pub use play::IllegalMoveError;
pub use position::{Position, PositionError};
pub use role::Role;
pub use san::{San, SanError, SanSyntaxError, Suffix};
pub use setup::Setup;
pub use square::{File, Rank, Square, SquareSyntaxError};
pub use uci::{IllegalUciError, Uci, UciSyntaxError};
pub use zobrist::Zobrist;

/// The examples of `crates/lucena/README.md`, run as doc tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExamples;
