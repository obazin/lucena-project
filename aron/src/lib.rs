use shakmaty::CastlingMode;

pub use crate::geometry::{
    BitboardOptionChain, ColorZoning, MinMax, OccupationMinMax, SquareZoning,
};
pub use crate::material::{BoardMaterial, MaterialCount};
pub use crate::strategy::StrategicalCharacteristics;
pub use pgn_reader::{BufferedReader, Nag, Outcome, RawComment, RawHeader, SanPlus, Skip, Visitor};
pub use shakmaty::fen::Fen;
pub use shakmaty::{
    Bitboard, Board, ByColor, ByRole, Color, File, FromSetup, Piece, Position, Rank, Role, Setup,
    Square,
};

mod geometry;
mod material;
mod strategy;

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
mod tests {

    use crate::*;

    #[test]
    fn test_position_from_str() {
        let e4c5 = "rnbqkbnr/pp1ppppp/8/2p5/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2";
        let position = position_from_str(e4c5).unwrap();
        let c5 = position.board().piece_at(Square::C5).unwrap();
        let e4 = position.board().piece_at(Square::E4).unwrap();
        assert!(
            c5.role == Role::Pawn
                && c5.color == Color::Black
                && e4.role == Role::Pawn
                && e4.color == Color::White
        );
    }
}
