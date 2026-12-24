use crate::{Bitboard, Chess, Color, File, Rank, Role, Square};

pub trait MinMax {
    fn min_rank(&self) -> u8;
    fn max_rank(&self) -> u8;
}

impl MinMax for Bitboard {
    #[inline]
    fn min_rank(&self) -> u8 {
        self.into_iter()
            .map(|sq| sq.rank())
            .min()
            .unwrap_or(Rank::Eighth)
            .index()
    }

    #[inline]
    fn max_rank(&self) -> u8 {
        self.into_iter()
            .map(|sq| sq.rank())
            .max()
            .unwrap_or(Rank::First)
            .index()
    }
}
pub trait BitboardOptionChain {
    fn merge_with(self, other: Option<Bitboard>) -> Bitboard;
    fn from_adjacent_files(file: File) -> Bitboard;
}

impl BitboardOptionChain for Bitboard {
    fn merge_with(self, other: Option<Bitboard>) -> Bitboard {
        other.map(|b| self | b).unwrap_or(self)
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

pub trait OccupationMinMax {
    fn white_pawns_min_rank(&self) -> u8;
    fn black_pawns_max_rank(&self) -> u8;
}

impl OccupationMinMax for Chess {
    #[inline]
    fn white_pawns_min_rank(&self) -> u8 {
        (self.board().by_role(Role::Pawn) & self.board().by_color(Color::White)).min_rank()
    }

    #[inline]
    fn black_pawns_max_rank(&self) -> u8 {
        (self.board().by_role(Role::Pawn) & self.board().by_color(Color::Black)).max_rank()
    }
}

pub trait SquareZoning {
    fn squares_ahead_including_adjacent(&self, pov: Color) -> Bitboard;
    fn territory(&self) -> Bitboard;
    fn defensive_pawn_rank(&self, side: Color) -> Option<Rank>;
    fn offensive_pawn_rank(&self, side: Color) -> Option<Rank>;
}

impl SquareZoning for Square {
    #[inline]
    fn squares_ahead_including_adjacent(&self, pov: Color) -> Bitboard {
        Bitboard::from_iter(
            (Bitboard::from_file(self.file()) | Bitboard::from_adjacent_files(self.file()))
                .into_iter()
                .filter(|sq| match pov {
                    Color::White => sq.rank() > self.rank(),
                    Color::Black => sq.rank() < self.rank(),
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

pub trait ColorZoning {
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

    #[test]
    fn test_board_min_rank() {
        let game_position =
            position_from_str("6k1/1B3ppp/8/P1n2P2/6P1/2B4P/KPr5/8 b - - 0 33").unwrap();
        assert!(
            (game_position.board().by_color(Color::White)
                & game_position.board().by_role(Role::Pawn))
            .min_rank()
                == 1
        );
    }

    #[test]
    fn test_board_max_rank() {
        let game_position = position_from_str("8/2pk4/3n4/3P3R/3K3p/8/8/8 b - - 1 45").unwrap();
        assert!(game_position.board().by_color(Color::White).max_rank() == 4);
        assert!(game_position.board().by_color(Color::Black).max_rank() == 6);
    }

    #[test]
    fn test_bitboard_merge_with() {
        assert!(Bitboard::WHITE_HALF.merge_with(None) == Bitboard::WHITE_HALF);
        assert!(Bitboard::WHITE_HALF.merge_with(Some(Bitboard::BLACK_HALF)) == Bitboard::FULL);
    }

    #[test]
    fn test_bitboard_from_adjacent_files() {
        let bitboard = Bitboard::from_adjacent_files(File::C);
        let bitboard2 = Bitboard::from_adjacent_files(File::A);
        assert_eq!(bitboard.count(), 16);
        assert_eq!(bitboard2.count(), 8);
    }

    #[test]
    fn test_pawns_min_rank() {
        let position =
            position_from_str("5k2/pp3p2/4pB2/3pP2P/n2P1P2/P1r5/1N1K2R1/8 b - - 1 41").unwrap();
        assert!(position.white_pawns_min_rank() == 2 && position.black_pawns_max_rank() == 6);
    }

    #[test]
    fn test_squares_ahead() {
        let c6 = Square::C6;
        let ahead_adjacent = c6.squares_ahead_including_adjacent(Color::White);
        let ahead_adjacent_black_pov = c6.squares_ahead_including_adjacent(Color::Black);
        assert!(ahead_adjacent.count() == 6 && ahead_adjacent_black_pov.count() == 15);
    }

    #[test]
    fn test_square_territory() {
        assert!(Square::C6.territory() == Color::Black.territory());
        assert!(Square::C2.territory() == Color::White.territory());
        assert!(Square::G4.territory() != Color::Black.territory());
        assert!(Square::G7.territory() != Color::White.territory());
        assert!(Square::G7.territory().contains(Square::A8));
        assert!(Square::G4.territory().contains(Square::A1));
    }

    #[test]
    fn test_square_defensive_pawn_rank() {
        assert!(Square::C6.defensive_pawn_rank(Color::White).unwrap() == Rank::Fifth);
        assert!(Square::C6.defensive_pawn_rank(Color::Black).unwrap() == Rank::Seventh);
    }

    #[test]
    fn test_square_offensive_pawn_rank() {
        assert!(Square::C6.offensive_pawn_rank(Color::White).unwrap() == Rank::Seventh);
        assert!(Square::C6.offensive_pawn_rank(Color::Black).unwrap() == Rank::Fifth);
    }

    #[test]
    fn test_color_zoning() {
        assert!(Color::White.territory() == Bitboard::WHITE_HALF);
        assert!(Color::Black.territory() == Bitboard::BLACK_HALF);
        assert!(
            Color::White.territory().contains(Square::A1)
                && !Color::White.territory().contains(Square::C8)
        );
        assert!(
            !Color::Black.territory().contains(Square::A1)
                && Color::Black.territory().contains(Square::C8)
        );
    }
}
