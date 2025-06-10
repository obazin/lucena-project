pub use crate::board::BitboardFacilities;
pub use crate::board::BoardFacilities;
pub use crate::material::{BoardMaterial, MaterialCount};
use shakmaty::Setup;
pub use shakmaty::{Bitboard, ByColor, ByRole};
pub type Chess = shakmaty::Chess;
pub use pgn_reader::{BufferedReader, Nag, Outcome, RawComment, RawHeader, SanPlus, Skip, Visitor};
pub use shakmaty::Board;
use shakmaty::CastlingMode;
pub use shakmaty::Color;
pub use shakmaty::FromSetup;
pub use shakmaty::Piece;
pub use shakmaty::Position;
pub use shakmaty::Role;
pub use shakmaty::Square;
pub use shakmaty::fen::Fen;

pub mod board;
pub mod material;

pub fn position_from_str(input: &str) -> Option<Chess> {
    if let Ok(fen) = Fen::from_ascii(input.as_bytes()) {
        Some(Chess::from_setup(fen.into_setup(), CastlingMode::Standard).unwrap())
    } else {
        None
    }
}

pub fn position_from_setup(setup: Setup) -> Chess {
    Chess::from_setup(setup, CastlingMode::Standard).expect("bad setup")
}

#[cfg(test)]
mod tests {}
