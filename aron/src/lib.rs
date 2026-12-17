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

/// The position a FEN describes, or `None` when the text is not a FEN or the
/// position it describes is illegal (no king, the side not to move in check…).
#[inline]
pub fn position_from_str(input: &str) -> Option<Chess> {
    let fen = Fen::from_ascii(input.as_bytes()).ok()?;
    Chess::from_setup(fen.into_setup(), CastlingMode::Standard).ok()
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

    #[test]
    fn test_position_from_str_refuses_what_is_not_a_legal_position() {
        // Not a FEN.
        assert!(position_from_str("e4 e5").is_none());
        // Well-formed FENs of positions that cannot occur: no kings, and Black
        // in check with White to move.
        assert!(position_from_str("8/8/8/8/8/8/8/8 w - - 0 1").is_none());
        assert!(position_from_str("4k3/8/8/8/8/8/8/4R1K1 w - - 0 1").is_none());
    }
}
