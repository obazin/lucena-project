use crate::{Bitboard, Chess, Color, File, Position, Rank, Square};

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
            .unwrap_or(shakmaty::Rank::Eighth) as u8
    }

    #[inline]
    fn max_rank(&self) -> u8 {
        self.into_iter()
            .map(|sq| sq.rank())
            .max()
            .unwrap_or(shakmaty::Rank::First) as u8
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
            .merge_with(file.offset(-1).map(Bitboard::from_file))
            .merge_with(file.offset(1).map(Bitboard::from_file))
    }
}

pub trait OccupationMinMax {
    fn white_pawns_min_rank(&self) -> u8;
    fn black_pawns_max_rank(&self) -> u8;
}

impl OccupationMinMax for Chess {
    #[inline]
    fn white_pawns_min_rank(&self) -> u8 {
        (self.board().pawns() & self.board().white()).min_rank()
    }

    #[inline]
    fn black_pawns_max_rank(&self) -> u8 {
        (self.board().pawns() & self.board().black()).max_rank()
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
        if Bitboard::NORTH.contains(*self) {
            Bitboard::NORTH
        } else {
            Bitboard::SOUTH
        }
    }

    fn defensive_pawn_rank(&self, side: Color) -> Option<Rank> {
        self.rank()
            .offset(if side == Color::White { -1 } else { 1 })
    }

    fn offensive_pawn_rank(&self, side: Color) -> Option<Rank> {
        self.rank()
            .offset(if side == Color::White { 1 } else { -1 })
    }
}

pub trait ColorZoning {
    fn territory(&self) -> Bitboard;
}

impl ColorZoning for Color {
    fn territory(&self) -> Bitboard {
        if *self == Color::White {
            Bitboard::SOUTH
        } else {
            Bitboard::NORTH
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
    fn test_squares_ahead() {
        let c6 = Square::C6;
        let ahead_adjacent = c6.squares_ahead_including_adjacent(Color::White);
        let ahead_adjacent_black_pov = c6.squares_ahead_including_adjacent(Color::Black);
        assert!(ahead_adjacent.count() == 6 && ahead_adjacent_black_pov.count() == 15);
    }
}
