//! The geometry of the board: the ranks a set of squares spans, the files beside a file, the squares ahead of a pawn, and each side's half.

use lucena::{Bitboard, Color, File, Position, Rank, Role, Square};

/// The ranks a set of squares spans.
pub trait MinMax {
    /// The index of the lowest rank with a square of the set, from 0 (the first rank) to 7; 7 when the set is empty.
    #[must_use]
    fn min_rank(&self) -> u8;

    /// The index of the highest rank with a square of the set, from 0 (the first rank) to 7; 0 when the set is empty.
    #[must_use]
    fn max_rank(&self) -> u8;
}

impl MinMax for Bitboard {
    #[inline]
    fn min_rank(&self) -> u8 {
        self.into_iter()
            .map(lucena::Square::rank)
            .min()
            .unwrap_or(Rank::Eighth)
            .index()
    }

    #[inline]
    fn max_rank(&self) -> u8 {
        self.into_iter()
            .map(lucena::Square::rank)
            .max()
            .unwrap_or(Rank::First)
            .index()
    }
}

/// Bitboards built from squares that may be off the board.
pub trait BitboardOptionChain {
    /// The squares of both sets, or of this one alone when there is no other.
    #[must_use]
    fn merge_with(self, other: Option<Bitboard>) -> Bitboard;

    /// The files on each side of `file`: two, or one for the a and h files.
    #[must_use]
    fn from_adjacent_files(file: File) -> Bitboard;
}

impl BitboardOptionChain for Bitboard {
    fn merge_with(self, other: Option<Bitboard>) -> Bitboard {
        other.map_or(self, |other| self | other)
    }

    fn from_adjacent_files(file: File) -> Bitboard {
        (Bitboard::EMPTY)
            .merge_with(file_at_offset(file, -1).map(Bitboard::from_file))
            .merge_with(file_at_offset(file, 1).map(Bitboard::from_file))
    }
}

#[inline]
fn file_at_offset(file: File, offset: i8) -> Option<File> {
    File::from_index(file.index().checked_add_signed(offset)?)
}

#[inline]
fn rank_at_offset(rank: Rank, offset: i8) -> Option<Rank> {
    Rank::from_index(rank.index().checked_add_signed(offset)?)
}

/// How far back each side's pawns still stand.
pub trait OccupationMinMax {
    /// The index of the rank of White's least advanced pawn; 7 without one.
    #[must_use]
    fn white_pawns_min_rank(&self) -> u8;

    /// The index of the rank of Black's least advanced pawn; 0 without one.
    #[must_use]
    fn black_pawns_max_rank(&self) -> u8;
}

impl OccupationMinMax for Position {
    #[inline]
    fn white_pawns_min_rank(&self) -> u8 {
        (self.board().by_role(Role::Pawn) & self.board().by_color(Color::White)).min_rank()
    }

    #[inline]
    fn black_pawns_max_rank(&self) -> u8 {
        (self.board().by_role(Role::Pawn) & self.board().by_color(Color::Black)).max_rank()
    }
}

/// Where a square stands for each side.
pub trait SquareZoning {
    /// The squares ahead of this one for `side`, on its file and the files beside it: where an opposing pawn stops a pawn here from being passed.
    #[must_use]
    fn squares_ahead_including_adjacent(&self, side: Color) -> Bitboard;

    /// The half of the board the square is in.
    #[must_use]
    fn territory(&self) -> Bitboard;

    /// The rank from which a pawn of `side` guards this square, `None` off the board.
    #[must_use]
    fn defensive_pawn_rank(&self, side: Color) -> Option<Rank>;

    /// The rank a pawn of `side` standing here attacks, `None` off the board.
    #[must_use]
    fn offensive_pawn_rank(&self, side: Color) -> Option<Rank>;
}

impl SquareZoning for Square {
    #[inline]
    fn squares_ahead_including_adjacent(&self, side: Color) -> Bitboard {
        Bitboard::from_iter(
            (Bitboard::from_file(self.file()) | Bitboard::from_adjacent_files(self.file()))
                .into_iter()
                .filter(|square| match side {
                    Color::White => square.rank() > self.rank(),
                    Color::Black => square.rank() < self.rank(),
                }),
        )
    }

    fn territory(&self) -> Bitboard {
        if Bitboard::BLACK_HALF.contains(*self) {
            Bitboard::BLACK_HALF
        } else {
            Bitboard::WHITE_HALF
        }
    }

    fn defensive_pawn_rank(&self, side: Color) -> Option<Rank> {
        rank_at_offset(self.rank(), if side == Color::White { -1 } else { 1 })
    }

    fn offensive_pawn_rank(&self, side: Color) -> Option<Rank> {
        rank_at_offset(self.rank(), if side == Color::White { 1 } else { -1 })
    }
}

/// The half of the board a side starts from.
pub trait ColorZoning {
    /// The four ranks of the side's half: the first to the fourth for White, the fifth to the eighth for Black.
    #[must_use]
    fn territory(&self) -> Bitboard;
}

impl ColorZoning for Color {
    fn territory(&self) -> Bitboard {
        if *self == Color::White {
            Bitboard::WHITE_HALF
        } else {
            Bitboard::BLACK_HALF
        }
    }
}

#[cfg(test)]
mod tests {

    use crate::*;
    use lucena::*;

    #[test]
    fn board_min_rank() {
        let game_position = position("6k1/1B3ppp/8/P1n2P2/6P1/2B4P/KPr5/8 b - - 0 33");
        assert_eq!(
            (game_position.board().by_color(Color::White) & game_position.board().by_role(Role::Pawn)).min_rank(),
            1
        );
    }

    #[test]
    fn board_max_rank() {
        let game_position = position("8/2pk4/3n4/3P3R/3K3p/8/8/8 b - - 1 45");
        assert_eq!(game_position.board().by_color(Color::White).max_rank(), 4);
        assert_eq!(game_position.board().by_color(Color::Black).max_rank(), 6);
    }

    #[test]
    fn bitboard_merge_with() {
        assert_eq!(Bitboard::WHITE_HALF.merge_with(None), Bitboard::WHITE_HALF);
        assert_eq!(
            Bitboard::WHITE_HALF.merge_with(Some(Bitboard::BLACK_HALF)),
            Bitboard::FULL
        );
    }

    #[test]
    fn bitboard_from_adjacent_files() {
        let bitboard = Bitboard::from_adjacent_files(File::C);
        let bitboard2 = Bitboard::from_adjacent_files(File::A);
        assert_eq!(bitboard.count(), 16);
        assert_eq!(bitboard2.count(), 8);
    }

    #[test]
    fn pawns_min_rank() {
        let position = position("5k2/pp3p2/4pB2/3pP2P/n2P1P2/P1r5/1N1K2R1/8 b - - 1 41");
        assert!(position.white_pawns_min_rank() == 2 && position.black_pawns_max_rank() == 6);
    }

    #[test]
    fn squares_ahead() {
        let c6 = Square::C6;
        let ahead_adjacent = c6.squares_ahead_including_adjacent(Color::White);
        let ahead_adjacent_black_pov = c6.squares_ahead_including_adjacent(Color::Black);
        assert!(ahead_adjacent.count() == 6 && ahead_adjacent_black_pov.count() == 15);
    }

    #[test]
    fn square_territory() {
        assert_eq!(Square::C6.territory(), Color::Black.territory());
        assert_eq!(Square::C2.territory(), Color::White.territory());
        assert_ne!(Square::G4.territory(), Color::Black.territory());
        assert_ne!(Square::G7.territory(), Color::White.territory());
        assert!(Square::G7.territory().contains(Square::A8));
        assert!(Square::G4.territory().contains(Square::A1));
    }

    #[test]
    fn square_defensive_pawn_rank() {
        assert_eq!(Square::C6.defensive_pawn_rank(Color::White).unwrap(), Rank::Fifth);
        assert_eq!(Square::C6.defensive_pawn_rank(Color::Black).unwrap(), Rank::Seventh);
    }

    #[test]
    fn square_offensive_pawn_rank() {
        assert_eq!(Square::C6.offensive_pawn_rank(Color::White).unwrap(), Rank::Seventh);
        assert_eq!(Square::C6.offensive_pawn_rank(Color::Black).unwrap(), Rank::Fifth);
    }

    #[test]
    fn color_zoning() {
        assert_eq!(Color::White.territory(), Bitboard::WHITE_HALF);
        assert_eq!(Color::Black.territory(), Bitboard::BLACK_HALF);
        assert!(Color::White.territory().contains(Square::A1) && !Color::White.territory().contains(Square::C8));
        assert!(!Color::Black.territory().contains(Square::A1) && Color::Black.territory().contains(Square::C8));
    }
}
