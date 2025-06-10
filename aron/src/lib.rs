use shakmaty::CastlingMode;
use shakmaty::Setup;

pub use crate::board::{BitboardFacilities, BoardFacilities};
pub use crate::material::{BoardMaterial, MaterialCount};
pub use pgn_reader::{BufferedReader, Nag, Outcome, RawComment, RawHeader, SanPlus, Skip, Visitor};
pub use shakmaty::fen::Fen;
pub use shakmaty::{
    Bitboard, Board, ByColor, ByRole, Color, FromSetup, Piece, Position, Role, Square,
};

pub mod board;
pub mod material;

pub type Chess = shakmaty::Chess;

#[inline]
pub fn position_from_str(input: &str) -> Option<Chess> {
    if let Ok(fen) = Fen::from_ascii(input.as_bytes()) {
        Some(Chess::from_setup(fen.into_setup(), CastlingMode::Standard).unwrap())
    } else {
        None
    }
}

#[inline]
pub fn position_from_setup(setup: Setup) -> Chess {
    Chess::from_setup(setup, CastlingMode::Standard).expect("bad setup")
}

#[cfg(test)]
mod tests {}
