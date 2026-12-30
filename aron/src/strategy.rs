//! What the pawns say of a board: open files, passed and isolated pawns, weak squares and outposts.

use lucena::{Bitboard, Board, Color, File, Role, Square};

use crate::{BitboardOptionChain, ColorZoning, MinMax, SquareZoning};

/// The strategic features of a board. None depends on the side to move, the castling rights or the clocks.
pub trait StrategicalCharacteristics {
    /// Whether `file` has no pawn.
    #[must_use]
    fn is_open_file(&self, file: File) -> bool;

    /// Whether `file` is semi-open for `color`: none of its pawns, and at least one of the opponent's.
    #[must_use]
    fn is_semi_open_file(&self, file: File, color: Color) -> bool;

    /// Whether a pawn of either side stands on `square` with no opposing pawn ahead of it, on its file or the files beside it.
    #[must_use]
    fn has_passed_pawn_at(&self, square: Square) -> bool;

    /// Whether a pawn of `color` stands on `square` with no pawn of its side on the files beside it.
    #[must_use]
    fn has_isolated_pawn_at(&self, square: Square, color: Color) -> bool;

    /// Whether `square`, in `side`'s half, can no longer be guarded by a pawn of `side` still in that half; `false` for a square of the other half.
    #[must_use]
    fn is_weak_square(&self, square: Square, side: Color) -> bool;

    /// Whether `square` is weak for `side`'s opponent and guarded by a pawn of `side`, whatever stands on it.
    #[must_use]
    fn is_potential_outpost(&self, square: Square, side: Color) -> bool;

    /// Whether a pawn of `side` guards `square`.
    #[must_use]
    fn square_is_controlled_by(&self, square: Square, side: Color) -> bool;
}

impl StrategicalCharacteristics for Board {
    #[inline]
    fn is_open_file(&self, file: File) -> bool {
        (Bitboard::from_file(file) & self.by_role(Role::Pawn)).is_empty()
    }

    #[inline]
    fn is_semi_open_file(&self, file: File, color: Color) -> bool {
        let pawns_on_file = Bitboard::from_file(file) & self.by_role(Role::Pawn);
        (pawns_on_file & self.by_color(color)).is_empty()
            && !(pawns_on_file & self.by_color(color.opposite())).is_empty()
    }

    #[inline]
    fn has_passed_pawn_at(&self, pawn_square: Square) -> bool {
        self.piece_at(pawn_square)
            .filter(|piece| piece.role() == Role::Pawn)
            .is_some_and(|pawn| {
                let opponent_pieces = self.by_color(pawn.color().opposite());
                let ahead_and_adjacent = pawn_square.squares_ahead_including_adjacent(pawn.color());
                (self.by_role(Role::Pawn) & opponent_pieces & ahead_and_adjacent).is_empty()
            })
    }

    #[inline]
    fn has_isolated_pawn_at(&self, pawn_square: Square, color: Color) -> bool {
        self.piece_at(pawn_square)
            .is_some_and(|piece| piece.role() == Role::Pawn && piece.color() == color)
            && (Bitboard::from_adjacent_files(pawn_square.file()) & self.by_role(Role::Pawn) & self.by_color(color))
                .is_empty()
    }

    #[inline]
    fn is_weak_square(&self, square: Square, side: Color) -> bool {
        if square.territory() != side.territory() {
            return false;
        }
        let adjacent_pawns_in_territory = side.territory()
            & Bitboard::from_adjacent_files(square.file())
            & self.by_role(Role::Pawn)
            & self.by_color(side);
        adjacent_pawns_in_territory.is_empty()
            || (if side == Color::White {
                adjacent_pawns_in_territory.min_rank() >= square.rank().index()
            } else {
                adjacent_pawns_in_territory.max_rank() <= square.rank().index()
            })
    }

    #[inline]
    fn is_potential_outpost(&self, square: Square, side: Color) -> bool {
        self.is_weak_square(square, side.opposite()) && self.square_is_controlled_by(square, side)
    }

    #[inline]
    fn square_is_controlled_by(&self, square: Square, side: Color) -> bool {
        square.defensive_pawn_rank(side).is_some_and(|pawn_control_rank| {
            !(Bitboard::from_rank(pawn_control_rank)
                & Bitboard::from_adjacent_files(square.file())
                & self.by_role(Role::Pawn)
                & self.by_color(side))
            .is_empty()
        })
    }
}

#[cfg(test)]
mod tests {

    use crate::*;
    use lucena::*;

    #[test]
    fn passed_pawn() {
        let position = position("8/4k3/8/8/2B3pP/2q3P1/p4PK1/3R4 w - - 0 66");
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
    fn semi_open_file() {
        let position = position("rnb1kb1r/1p3ppp/p2ppn2/6B1/3NPP2/2N5/PqPQ2PP/R3KB1R w KQkq - 0 9");
        assert!(position.board().is_semi_open_file(File::C, Color::Black));
        assert!(!position.board().is_open_file(File::C));
        assert!(position.board().is_semi_open_file(File::B, Color::White));
        assert!(!position.board().is_open_file(File::B));
    }

    #[test]
    fn open_file() {
        let position = position("2rr2k1/pp2ppbp/6p1/1R6/3nP1b1/5NP1/PB3PBP/3R2K1 w - - 0 21");
        assert!(position.board().is_open_file(File::C));
        assert!(!position.board().is_semi_open_file(File::C, Color::White));
        assert!(position.board().is_open_file(File::D));
        assert!(!position.board().is_semi_open_file(File::D, Color::White));
    }

    #[test]
    fn isolated_pawn() {
        let position = position("rnbqkb1r/pp2pppp/5n2/8/2BP4/2N5/PP3PPP/R1BQK1NR b KQkq - 0 6");
        assert!(position.board().has_isolated_pawn_at(Square::D4, Color::White));
    }

    #[test]
    fn weak_square() {
        let sveshnikov = position("r1bqkb1r/pp1p1ppp/2n2n2/1N2p3/4P3/2N5/PPP2PPP/R1BQKB1R b KQkq - 1 6");
        assert!(sveshnikov.board().is_weak_square(Square::D5, Color::Black));
        assert!(!sveshnikov.board().is_weak_square(Square::E6, Color::Black));
        assert!(!sveshnikov.board().is_weak_square(Square::B1, Color::Black));

        let pirc_austrian_attack = position("rnbqkb1r/ppp1pp1p/3p1np1/8/3PPP2/2N5/PPP3PP/R1BQKBNR b KQkq - 0 4");
        assert!(pirc_austrian_attack.board().is_weak_square(Square::E3, Color::White));
        assert!(!pirc_austrian_attack.board().is_weak_square(Square::G4, Color::White));
        assert!(!pirc_austrian_attack.board().is_weak_square(Square::H8, Color::White));
    }

    #[test]
    fn weak_square_ignores_opponent_pawns() {
        // Black has no pawn able to defend d5: the white pawn on e6 sits on an
        // adjacent file inside Black's territory but can never guard d5 for Black.
        let white_pawn_in_black_territory = position("4k3/8/4P3/8/8/8/8/4K3 w - - 0 1");
        assert!(
            white_pawn_in_black_territory
                .board()
                .is_weak_square(Square::D5, Color::Black)
        );

        // Symmetric case: the black pawn on d2 cannot guard e3 for White.
        let black_pawn_in_white_territory = position("4k3/8/8/8/8/8/3p4/7K w - - 0 1");
        assert!(
            black_pawn_in_white_territory
                .board()
                .is_weak_square(Square::E3, Color::White)
        );
    }

    #[test]
    fn potential_outpost() {
        let petrosian_rashkovsky_76 = position("r2qr1k1/p4pbp/3p4/2pPn2p/p3P3/4N2R/1PQ2PPP/2B2NK1 w - - 0 19");
        assert!(
            petrosian_rashkovsky_76
                .board()
                .is_potential_outpost(Square::F5, Color::White)
        );
        assert!(
            !petrosian_rashkovsky_76
                .board()
                .is_potential_outpost(Square::E6, Color::White)
        );
        assert!(
            petrosian_rashkovsky_76
                .board()
                .is_potential_outpost(Square::B4, Color::Black)
        );
        assert!(
            !petrosian_rashkovsky_76
                .board()
                .is_potential_outpost(Square::G4, Color::Black)
        );
    }
}
