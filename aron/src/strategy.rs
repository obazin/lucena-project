use shakmaty::Bitboard;

use crate::{BitboardOptionChain, Board, Color, File, Role, Square, SquareZoning};

pub trait StrategicalCharacteristics {
    fn is_open_file(&self, file: File) -> bool;
    fn is_semi_open_file(&self, file: File, color: Color) -> bool;
    fn has_passed_pawn_at(&self, square: Square) -> bool;
    fn has_isolated_pawn_at(&self, square: Square, color: Color) -> bool;
}

impl StrategicalCharacteristics for Board {
    #[inline]
    fn is_open_file(&self, file: File) -> bool {
        (Bitboard::from_file(file) & self.pawns()).is_empty()
    }

    #[inline]
    fn is_semi_open_file(&self, file: File, color: Color) -> bool {
        let pawns_on_file = Bitboard::from_file(file) & self.pawns();
        (pawns_on_file & self.by_color(color)).is_empty()
            && !(pawns_on_file & self.by_color(color.other())).is_empty()
    }

    #[inline]
    fn has_passed_pawn_at(&self, pawn_square: Square) -> bool {
        self.piece_at(pawn_square)
            .filter(|piece| piece.role == Role::Pawn)
            .map(|pawn| {
                let opponent_pieces = self.by_color(pawn.color.other());
                let ahead_and_adjacent = pawn_square.squares_ahead_including_adjacent(pawn.color);
                (self.pawns() & opponent_pieces & ahead_and_adjacent).is_empty()
            })
            .unwrap_or(false)
    }

    #[inline]
    fn has_isolated_pawn_at(&self, pawn_square: Square, color: Color) -> bool {
        self.piece_at(pawn_square)
            .map(|p| p.role == Role::Pawn && p.color == color)
            .unwrap_or(false)
            && (Bitboard::from_adjacent_files(pawn_square.file())
                & self.pawns()
                & self.by_color(color))
            .is_empty()
    }
}

#[cfg(test)]
mod tests {

    use crate::*;

    #[test]
    fn test_passed_pawn() {
        let position = position_from_str("8/4k3/8/8/2B3pP/2q3P1/p4PK1/3R4 w - - 0 66").unwrap();
        let a2 = Square::A2;
        let h4 = Square::H4;
        let h3 = Square::H3;
        let b8 = Square::B8;
        let f2 = Square::F2;
        let g3 = Square::G3;
        let g4 = Square::G4;
        assert!(position.board().has_passed_pawn_at(a2));
        assert!(position.board().has_passed_pawn_at(h4));
        assert!(!position.board().has_passed_pawn_at(h3));
        assert!(!position.board().has_passed_pawn_at(b8));
        assert!(!position.board().has_passed_pawn_at(f2));
        assert!(!position.board().has_passed_pawn_at(g3));
        assert!(!position.board().has_passed_pawn_at(g4));
    }

    #[test]
    fn test_semi_open_file() {
        let position =
            position_from_str("rnb1kb1r/1p3ppp/p2ppn2/6B1/3NPP2/2N5/PqPQ2PP/R3KB1R w KQkq - 0 9")
                .unwrap();
        assert!(position.board().is_semi_open_file(File::C, Color::Black));
        assert!(!position.board().is_open_file(File::C));
        assert!(position.board().is_semi_open_file(File::B, Color::White));
        assert!(!position.board().is_open_file(File::B));
    }

    #[test]
    fn test_open_file() {
        let position =
            position_from_str("2rr2k1/pp2ppbp/6p1/1R6/3nP1b1/5NP1/PB3PBP/3R2K1 w - - 0 21")
                .unwrap();
        assert!(position.board().is_open_file(File::C));
        assert!(!position.board().is_semi_open_file(File::C, Color::White));
        assert!(position.board().is_open_file(File::D));
        assert!(!position.board().is_semi_open_file(File::D, Color::White));
    }

    #[test]
    fn test_isolated_pawn() {
        let position =
            position_from_str("rnbqkb1r/pp2pppp/5n2/8/2BP4/2N5/PP3PPP/R1BQK1NR b KQkq - 0 6")
                .unwrap();
        assert!(
            position
                .board()
                .has_isolated_pawn_at(Square::D4, Color::White)
        );
    }
}
