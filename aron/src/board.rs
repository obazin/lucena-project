use crate::Chess;
use shakmaty::Bitboard;
use shakmaty::Position;

pub trait BitboardFacilities {
    fn min_rank(&self) -> u8;
    fn max_rank(&self) -> u8;
}

impl BitboardFacilities for Bitboard {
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

pub trait BoardFacilities {
    fn white_pawns_min_rank(&self) -> u8;
    fn black_pawns_max_rank(&self) -> u8;
}

impl BoardFacilities for Chess {
    #[inline]
    fn white_pawns_min_rank(&self) -> u8 {
        (self.board().pawns() & self.board().white()).min_rank()
    }

    #[inline]
    fn black_pawns_max_rank(&self) -> u8 {
        (self.board().black() & self.board().black()).max_rank()
    }
}
