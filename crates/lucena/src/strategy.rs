//! The strategic features of a board, behind the feature `strategy`: open files, passed and isolated pawns, weak squares and outposts.
//!
//! The rules say what a player may do; these name what a player sees. Each is a method of [`Board`] that reads the pieces alone, never the side to move, the castling rights or the clocks, and allocates nothing.

use crate::attacks::pawn_attacks;
use crate::{Bitboard, Board, Color, File, Piece, Rank, Role, Square};

/// The strategic features, with the feature `strategy`.
///
/// ```
/// use lucena::{Color, File, Position, Square};
///
/// // Sveshnikov Sicilian: Black has given up the d5 square.
/// let position = Position::from_fen("r1bqkb1r/pp1p1ppp/2n2n2/1N2p3/4P3/2N5/PPP2PPP/R1BQKB1R b KQkq - 1 6")?;
/// assert!(position.board().is_weak_square(Square::D5, Color::Black));
/// assert!(position.board().is_semi_open_file(File::C, Color::Black));
/// # Ok::<(), lucena::FenError>(())
/// ```
impl Board {
    /// Whether `file` has no pawn.
    #[inline]
    #[must_use]
    pub fn is_open_file(&self, file: File) -> bool {
        (Bitboard::from_file(file) & self.by_role(Role::Pawn)).is_empty()
    }

    /// Whether `file` is semi-open for `color`: none of its pawns, and at least one of the opponent's.
    #[inline]
    #[must_use]
    pub fn is_semi_open_file(&self, file: File, color: Color) -> bool {
        (Bitboard::from_file(file) & self.pawns(color)).is_empty() && !self.is_open_file(file)
    }

    /// Whether a pawn of either side stands on `square` with no opposing pawn ahead of it, on its file or the files beside it.
    #[inline]
    #[must_use]
    pub fn has_passed_pawn_at(&self, square: Square) -> bool {
        self.piece_at(square).is_some_and(|piece| {
            let files = Bitboard::from_file(square.file()) | adjacent_files(square.file());
            let ahead = files & ranks_ahead(square.rank(), piece.color());
            piece.role() == Role::Pawn && (ahead & self.pawns(piece.color().opposite())).is_empty()
        })
    }

    /// Whether a pawn of `color` stands on `square` with no pawn of its side on the files beside it.
    #[inline]
    #[must_use]
    pub fn has_isolated_pawn_at(&self, square: Square, color: Color) -> bool {
        let pawns = self.pawns(color);
        pawns.contains(square) && (adjacent_files(square.file()) & pawns).is_empty()
    }

    /// Whether `square` is in `color`'s half and none of its pawns stands behind it on the files beside it: no pawn of `color` can guard it any more, unless a capture brings one to those files. The first two ranks of a side are always weak, since its pawns never guard them; `false` for a square of the other half.
    #[inline]
    #[must_use]
    pub fn is_weak_square(&self, square: Square, color: Color) -> bool {
        let half = match color {
            Color::White => Bitboard::WHITE_HALF,
            Color::Black => Bitboard::BLACK_HALF,
        };
        let behind = adjacent_files(square.file()) & ranks_ahead(square.rank(), color.opposite());
        half.contains(square) && (behind & self.pawns(color)).is_empty()
    }

    /// Whether `square` is weak for `color`'s opponent and guarded by a pawn of `color`, whatever stands on it.
    #[inline]
    #[must_use]
    pub fn is_potential_outpost(&self, square: Square, color: Color) -> bool {
        self.is_weak_square(square, color.opposite()) && self.is_guarded_by_pawn(square, color)
    }

    /// Whether a pawn of `color` guards `square`.
    #[inline]
    #[must_use]
    pub fn is_guarded_by_pawn(&self, square: Square, color: Color) -> bool {
        // The squares a pawn guards this one from are those an opposing pawn standing here would attack.
        !(pawn_attacks(color.opposite(), square) & self.pawns(color)).is_empty()
    }

    fn pawns(&self, color: Color) -> Bitboard {
        self.by_piece(Piece::new(color, Role::Pawn))
    }
}

/// The files beside `file`: two, or one for the a and h files.
fn adjacent_files(file: File) -> Bitboard {
    let squares = |index: Option<u8>| {
        index
            .and_then(File::from_index)
            .map_or(Bitboard::EMPTY, Bitboard::from_file)
    };
    squares(file.index().checked_sub(1)) | squares(file.index().checked_add(1))
}

/// The ranks a pawn of `color` standing on `rank` has before it.
fn ranks_ahead(rank: Rank, color: Color) -> Bitboard {
    let below = (1 << (8 * u32::from(rank.index()))) - 1;
    Bitboard::from_bits(match color {
        Color::White => !(below | (0xFF << (8 * u32::from(rank.index())))),
        Color::Black => below,
    })
}

#[cfg(test)]
mod tests {
    use crate::{Board, Color, File, Piece, Position, Role, Square};

    fn board(fen: &str) -> Board {
        Position::from_fen_lenient(fen).unwrap().board()
    }

    fn with_pawns(pawns: &[(Color, Square)]) -> Board {
        let mut board = Board::empty();
        for (color, square) in pawns {
            board.set_piece(*square, Piece::new(*color, Role::Pawn));
        }
        board
    }

    #[test]
    fn a_file_is_open_without_pawns_and_semi_open_without_ones_own() {
        let najdorf = board("rnb1kb1r/1p3ppp/p2ppn2/6B1/3NPP2/2N5/PqPQ2PP/R3KB1R w KQkq - 0 9");
        assert!(najdorf.is_semi_open_file(File::C, Color::Black));
        assert!(!najdorf.is_semi_open_file(File::C, Color::White));
        assert!(!najdorf.is_open_file(File::C));
        assert!(najdorf.is_semi_open_file(File::B, Color::White));
        assert!(!najdorf.is_open_file(File::B));

        let open_center = board("2rr2k1/pp2ppbp/6p1/1R6/3nP1b1/5NP1/PB3PBP/3R2K1 w - - 0 21");
        for file in [File::C, File::D] {
            assert!(open_center.is_open_file(file));
            assert!(!open_center.is_semi_open_file(file, Color::White));
        }
    }

    #[test]
    fn a_passed_pawn_has_no_opposing_pawn_ahead_on_its_file_or_beside_it() {
        let endgame = board("8/4k3/8/8/2B3pP/2q3P1/p4PK1/3R4 w - - 0 66");
        for square in [Square::A2, Square::H4] {
            assert!(endgame.has_passed_pawn_at(square), "{square}");
        }
        // No pawn stands on h3 and b8; the pawns of f2, g3 and g4 face one another.
        for square in [Square::H3, Square::B8, Square::F2, Square::G3, Square::G4] {
            assert!(!endgame.has_passed_pawn_at(square), "{square}");
        }
    }

    /// The files do not wrap around the board: a pawn of the h-file stops none of the a-file.
    #[test]
    fn the_a_and_h_files_are_not_beside_each_other() {
        let edges = with_pawns(&[
            (Color::White, Square::A4),
            (Color::Black, Square::H6),
            (Color::White, Square::H5),
        ]);
        assert!(edges.has_passed_pawn_at(Square::A4));
        assert!(edges.has_isolated_pawn_at(Square::A4, Color::White));
        assert!(!edges.is_guarded_by_pawn(Square::A6, Color::White));
        assert!(!edges.is_guarded_by_pawn(Square::A5, Color::Black));
    }

    #[test]
    fn a_pawn_level_with_another_or_past_it_does_not_stop_it() {
        let level = with_pawns(&[
            (Color::White, Square::E5),
            (Color::Black, Square::D5),
            (Color::Black, Square::F4),
        ]);
        for square in [Square::E5, Square::D5, Square::F4] {
            assert!(level.has_passed_pawn_at(square), "{square}");
        }
    }

    #[test]
    fn an_isolated_pawn_has_no_pawn_of_its_side_beside_it() {
        let queens_gambit = board("rnbqkb1r/pp2pppp/5n2/8/2BP4/2N5/PP3PPP/R1BQK1NR b KQkq - 0 6");
        assert!(queens_gambit.has_isolated_pawn_at(Square::D4, Color::White));
        assert!(!queens_gambit.has_isolated_pawn_at(Square::D4, Color::Black));
        assert!(!queens_gambit.has_isolated_pawn_at(Square::A2, Color::White));
        assert!(!queens_gambit.has_isolated_pawn_at(Square::C4, Color::White));
    }

    #[test]
    fn a_weak_square_is_in_its_sides_half_with_no_pawn_behind_beside_it() {
        let sveshnikov = board("r1bqkb1r/pp1p1ppp/2n2n2/1N2p3/4P3/2N5/PPP2PPP/R1BQKB1R b KQkq - 1 6");
        assert!(sveshnikov.is_weak_square(Square::D5, Color::Black));
        assert!(!sveshnikov.is_weak_square(Square::E6, Color::Black));
        assert!(!sveshnikov.is_weak_square(Square::B1, Color::Black));

        let austrian_attack = board("rnbqkb1r/ppp1pp1p/3p1np1/8/3PPP2/2N5/PPP3PP/R1BQKBNR b KQkq - 0 4");
        assert!(austrian_attack.is_weak_square(Square::E3, Color::White));
        assert!(!austrian_attack.is_weak_square(Square::G4, Color::White));
        assert!(!austrian_attack.is_weak_square(Square::H8, Color::White));
    }

    #[test]
    fn the_first_two_ranks_of_a_side_are_always_weak() {
        let starting = Board::starting();
        for square in [Square::A1, Square::A2, Square::E2] {
            assert!(starting.is_weak_square(square, Color::White), "{square}");
        }
        for square in [Square::H8, Square::A7, Square::E7] {
            assert!(starting.is_weak_square(square, Color::Black), "{square}");
        }
        assert!(!starting.is_weak_square(Square::E3, Color::White));
        assert!(!starting.is_weak_square(Square::E6, Color::Black));
    }

    /// A white pawn on e6 stands beside d5 and guards nothing for Black, and a black one on d2 nothing for White.
    #[test]
    fn an_opposing_pawn_does_not_keep_a_square_from_being_weak() {
        assert!(with_pawns(&[(Color::White, Square::E6)]).is_weak_square(Square::D5, Color::Black));
        assert!(with_pawns(&[(Color::Black, Square::D2)]).is_weak_square(Square::E3, Color::White));
    }

    #[test]
    fn a_potential_outpost_is_weak_for_the_opponent_and_guarded_by_a_pawn() {
        let petrosian_rashkovsky = board("r2qr1k1/p4pbp/3p4/2pPn2p/p3P3/4N2R/1PQ2PPP/2B2NK1 w - - 0 19");
        assert!(petrosian_rashkovsky.is_potential_outpost(Square::F5, Color::White));
        assert!(!petrosian_rashkovsky.is_potential_outpost(Square::E6, Color::White));
        assert!(petrosian_rashkovsky.is_potential_outpost(Square::B4, Color::Black));
        assert!(!petrosian_rashkovsky.is_potential_outpost(Square::G4, Color::Black));
    }

    #[test]
    fn a_pawn_guards_the_squares_it_attacks() {
        let pawns = with_pawns(&[(Color::White, Square::E4), (Color::Black, Square::A7)]);
        for (square, color, guarded) in [
            (Square::D5, Color::White, true),
            (Square::F5, Color::White, true),
            (Square::E5, Color::White, false),
            (Square::D3, Color::White, false),
            (Square::D5, Color::Black, false),
            (Square::B6, Color::Black, true),
            (Square::A6, Color::Black, false),
        ] {
            assert_eq!(pawns.is_guarded_by_pawn(square, color), guarded, "{square} {color:?}");
        }
    }
}
