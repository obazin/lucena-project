//! Castling rights: which of the four castlings each side may still make.
//!
//! A right is lost for good once its king or rook has moved (FIDE Laws of Chess, Article 3.8.2.1); whether castling is possible now, with the squares between free and not attacked, is a question of the position, not of the rights.

use crate::Color;

/// The wing a king castles towards: the kingside, towards the h-file, or the queenside, towards the a-file.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum CastlingSide {
    /// Castling with the rook of the h-file, the king going to the g-file.
    King,
    /// Castling with the rook of the a-file, the king going to the c-file.
    Queen,
}

/// The castling rights both sides still hold, of the four: White's kingside and queenside, Black's kingside and queenside.
///
/// ```
/// use judith::{CastlingRights, CastlingSide, Color};
///
/// let mut rights = CastlingRights::ALL;
/// rights.remove(Color::White, CastlingSide::Queen);
/// assert!(rights.contains(Color::White, CastlingSide::King));
/// assert!(!rights.contains(Color::White, CastlingSide::Queen));
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct CastlingRights(u8);

impl CastlingRights {
    /// No right at all.
    pub const NONE: CastlingRights = CastlingRights(0);

    /// The four rights, as at the start of a game.
    pub const ALL: CastlingRights = CastlingRights(0b1111);

    /// The bit of one right: White's kingside, White's queenside, Black's kingside, Black's queenside, from the lowest.
    const fn bit(color: Color, side: CastlingSide) -> u8 {
        let side = match side {
            CastlingSide::King => 0,
            CastlingSide::Queen => 1,
        };
        1 << (color.index() * 2 + side)
    }

    /// The four rights as bits, White's kingside the lowest, then White's queenside, Black's kingside and Black's queenside: the order of their Zobrist keys.
    #[must_use]
    pub(crate) const fn bits(self) -> u8 {
        self.0
    }

    /// The rights held both in `self` and in `other`.
    #[must_use]
    pub(crate) const fn intersection(self, other: CastlingRights) -> CastlingRights {
        CastlingRights(self.0 & other.0)
    }

    /// Whether `color` may still castle on `side`.
    #[must_use]
    pub const fn contains(self, color: Color, side: CastlingSide) -> bool {
        self.0 & CastlingRights::bit(color, side) != 0
    }

    /// Gives `color` the right to castle on `side`.
    pub const fn insert(&mut self, color: Color, side: CastlingSide) {
        self.0 |= CastlingRights::bit(color, side);
    }

    /// Writes the rights as FEN's third field does (PGN standard, section 16.1.3.3): `-` for none, else the letters held of `K`, `Q`, `k` and `q`, in that order.
    pub(crate) fn write_fen(self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        if self == CastlingRights::NONE {
            return formatter.write_str("-");
        }
        for (color, side, letter) in [
            (Color::White, CastlingSide::King, "K"),
            (Color::White, CastlingSide::Queen, "Q"),
            (Color::Black, CastlingSide::King, "k"),
            (Color::Black, CastlingSide::Queen, "q"),
        ] {
            if self.contains(color, side) {
                formatter.write_str(letter)?;
            }
        }
        Ok(())
    }

    /// Takes from `color` the right to castle on `side`.
    pub const fn remove(&mut self, color: Color, side: CastlingSide) {
        self.0 &= !CastlingRights::bit(color, side);
    }
}

impl core::fmt::Debug for CastlingRights {
    /// The rights as FEN writes them: `KQkq`, `Kq`, or `-` for none.
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.write_fen(formatter)
    }
}

#[cfg(test)]
mod tests {
    use super::{CastlingRights, CastlingSide};
    use crate::Color;

    /// The four rights, in the order FEN writes them: K, Q, k, q.
    const RIGHTS: [(Color, CastlingSide); 4] = [
        (Color::White, CastlingSide::King),
        (Color::White, CastlingSide::Queen),
        (Color::Black, CastlingSide::King),
        (Color::Black, CastlingSide::Queen),
    ];

    #[test]
    fn none_holds_no_right_and_all_holds_the_four() {
        for (color, side) in RIGHTS {
            assert!(!CastlingRights::NONE.contains(color, side), "{color:?} {side:?}");
            assert!(CastlingRights::ALL.contains(color, side), "{color:?} {side:?}");
        }
    }

    /// Each of the 16 sets of rights, built by inserting, holds exactly its own rights; removing one right leaves the others, and inserting a right held already changes nothing.
    #[test]
    fn each_right_is_inserted_and_removed_on_its_own() {
        for chosen in 0..16_u8 {
            let held = |index: usize| chosen >> index & 1 == 1;
            let mut rights = CastlingRights::NONE;
            for (index, (color, side)) in RIGHTS.into_iter().enumerate() {
                if held(index) {
                    rights.insert(color, side);
                }
            }
            for (index, (color, side)) in RIGHTS.into_iter().enumerate() {
                assert_eq!(
                    rights.contains(color, side),
                    held(index),
                    "{chosen:04b}: {color:?} {side:?}"
                );
            }
            for (removed_index, (color, side)) in RIGHTS.into_iter().enumerate() {
                let mut fewer = rights;
                fewer.remove(color, side);
                for (index, (other_color, other_side)) in RIGHTS.into_iter().enumerate() {
                    assert_eq!(
                        fewer.contains(other_color, other_side),
                        held(index) && index != removed_index
                    );
                }
                let mut same = rights;
                if held(removed_index) {
                    same.insert(color, side);
                    assert_eq!(same, rights);
                }
            }
        }
    }

    #[test]
    fn rights_are_debugged_as_their_fen_letters() {
        assert_eq!(format!("{:?}", CastlingRights::ALL), "KQkq");
        assert_eq!(format!("{:?}", CastlingRights::NONE), "-");
        let mut rights = CastlingRights::NONE;
        rights.insert(Color::Black, CastlingSide::Queen);
        rights.insert(Color::White, CastlingSide::King);
        assert_eq!(format!("{rights:?}"), "Kq");
    }
}
