//! Bitboards: sets of squares.
//!
//! A question about many squares at once (which of these squares are on the second rank? which are in both sets?) is one set operation on bitboards instead of a loop. A [`Bitboard`] is built from squares, files and ranks, combined with the set operators, and iterated square by square.

use crate::{File, Rank, Square};

/// A set of squares, small enough to copy freely and to combine with one instruction per operation.
///
/// Set operations on bitboards replace loops over squares.
///
/// ```
/// use lucena::{Bitboard, Rank, Square};
///
/// let diagonal: Bitboard = [Square::A1, Square::B2, Square::C3, Square::D4].into_iter().collect();
/// let on_the_second_rank = diagonal & Bitboard::from_rank(Rank::Second);
/// assert_eq!(on_the_second_rank.into_iter().collect::<Vec<Square>>(), [Square::B2]);
/// assert_eq!((diagonal - on_the_second_rank).count(), 3);
/// assert!((!diagonal).contains(Square::H8));
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
// Bit `n` stands for the square of index `n`: a1 is bit 0, h8 bit 63.
pub struct Bitboard(u64);

impl Bitboard {
    /// The empty set.
    pub const EMPTY: Bitboard = Bitboard(0);

    /// The set of all 64 squares.
    pub const FULL: Bitboard = Bitboard(u64::MAX);

    /// White's half of the board: ranks 1 to 4.
    pub const WHITE_HALF: Bitboard = Bitboard(0x0000_0000_FFFF_FFFF);

    /// Black's half of the board: ranks 5 to 8.
    pub const BLACK_HALF: Bitboard = Bitboard(0xFFFF_FFFF_0000_0000);

    /// The 32 light squares, h1 and a8 among them.
    pub(crate) const LIGHT_SQUARES: Bitboard = Bitboard(0x55AA_55AA_55AA_55AA);

    /// The 32 dark squares, a1 and h8 among them.
    pub(crate) const DARK_SQUARES: Bitboard = Bitboard(0xAA55_AA55_AA55_AA55);

    /// The eight squares of `file`.
    #[must_use]
    pub const fn from_file(file: File) -> Bitboard {
        Bitboard(0x0101_0101_0101_0101 << file.index())
    }

    /// The eight squares of `rank`.
    #[must_use]
    pub const fn from_rank(rank: Rank) -> Bitboard {
        Bitboard(0xFF << (8 * rank.index()))
    }

    /// The set holding `square` alone.
    #[must_use]
    pub(crate) const fn from_square(square: Square) -> Bitboard {
        Bitboard(1 << square.index())
    }

    /// Whether `square` is in the set.
    #[must_use]
    pub const fn contains(self, square: Square) -> bool {
        self.0 & Bitboard::from_square(square).0 != 0
    }

    /// Adds `square` to the set; adding a square already there changes nothing.
    pub const fn insert(&mut self, square: Square) {
        self.0 |= Bitboard::from_square(square).0;
    }

    /// Takes `square` out of the set; removing a square not there changes nothing.
    pub const fn remove(&mut self, square: Square) {
        self.0 &= !Bitboard::from_square(square).0;
    }

    /// The set with `square` added.
    #[must_use]
    pub const fn with(self, square: Square) -> Bitboard {
        Bitboard(self.0 | Bitboard::from_square(square).0)
    }

    /// The set with `square` taken out.
    #[must_use]
    pub const fn without(self, square: Square) -> Bitboard {
        Bitboard(self.0 & !Bitboard::from_square(square).0)
    }

    /// The number of squares in the set, from 0 to 64.
    #[must_use]
    pub const fn count(self) -> u32 {
        self.0.count_ones()
    }

    /// Whether the set holds no square.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// The set whose bit `n` stands for the square of index `n`; for the attack tables, which multiply the bits.
    #[must_use]
    pub(crate) const fn from_bits(bits: u64) -> Bitboard {
        Bitboard(bits)
    }

    /// The set's bits, bit `n` standing for the square of index `n`; for the attack tables.
    #[must_use]
    pub(crate) const fn bits(self) -> u64 {
        self.0
    }

    /// The squares in either set, as `|` but usable in a `const fn`.
    #[must_use]
    pub(crate) const fn union(self, other: Bitboard) -> Bitboard {
        Bitboard(self.0 | other.0)
    }

    /// The squares in both sets, as `&` but usable in a `const fn`.
    #[must_use]
    pub(crate) const fn intersection(self, other: Bitboard) -> Bitboard {
        Bitboard(self.0 & other.0)
    }

    /// The squares of `self` not in `other`, as `-` but usable in a `const fn`.
    #[must_use]
    pub(crate) const fn difference(self, other: Bitboard) -> Bitboard {
        Bitboard(self.0 & !other.0)
    }

    /// The square of the set with the lowest index (the nearest a1, rank by rank), or `None` when the set is empty.
    #[must_use]
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the trailing zeros of a non-zero u64 are fewer than 64"
    )]
    pub const fn first(self) -> Option<Square> {
        if self.0 == 0 {
            None
        } else {
            Square::from_index(self.0.trailing_zeros() as u8)
        }
    }
}

impl From<Square> for Bitboard {
    /// The set holding `square` alone.
    fn from(square: Square) -> Bitboard {
        Bitboard::from_square(square)
    }
}

impl core::fmt::Debug for Bitboard {
    /// Writes the set's square names in ascending order, as `{a1, e4}`.
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter
            .debug_set()
            .entries(Square::ALL.iter().filter(|square| self.contains(**square)))
            .finish()
    }
}

/// The squares of a [`Bitboard`], from the lowest index to the highest (a1, b1, … h8), as its [`IntoIterator`] yields them.
///
/// ```
/// use lucena::{Bitboard, Square};
///
/// let set = Bitboard::from(Square::E4).with(Square::A1);
/// assert_eq!(set.into_iter().collect::<Vec<Square>>(), [Square::A1, Square::E4]);
/// ```
#[derive(Clone, Debug)]
#[must_use = "iterators are lazy and do nothing unless consumed"]
pub struct Squares(Bitboard);

impl Iterator for Squares {
    type Item = Square;

    fn next(&mut self) -> Option<Square> {
        let square = self.0.first()?;
        self.0.remove(square);
        Some(square)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let left = self.0.count() as usize;
        (left, Some(left))
    }
}

impl ExactSizeIterator for Squares {}

impl core::iter::FusedIterator for Squares {}

impl IntoIterator for Bitboard {
    type Item = Square;
    type IntoIter = Squares;

    /// The set's squares, from the lowest index to the highest.
    fn into_iter(self) -> Squares {
        Squares(self)
    }
}

impl FromIterator<Square> for Bitboard {
    /// The set of the squares given; a square given twice is in the set once.
    fn from_iter<Source: IntoIterator<Item = Square>>(squares: Source) -> Bitboard {
        let mut set = Bitboard::EMPTY;
        for square in squares {
            set.insert(square);
        }
        set
    }
}

/// Implements a binary set operator and its assigning form between bitboards, from the operation on their bits.
macro_rules! set_operator {
    ($trait:ident, $method:ident, $assign_trait:ident, $assign_method:ident, $meaning:literal, |$left:ident, $right:ident| $bits:expr) => {
        impl core::ops::$trait for Bitboard {
            type Output = Bitboard;

            #[doc = $meaning]
            fn $method(self, other: Bitboard) -> Bitboard {
                let ($left, $right) = (self.0, other.0);
                Bitboard($bits)
            }
        }

        impl core::ops::$assign_trait for Bitboard {
            #[doc = $meaning]
            fn $assign_method(&mut self, other: Bitboard) {
                let ($left, $right) = (self.0, other.0);
                self.0 = $bits;
            }
        }
    };
}

set_operator!(
    BitAnd,
    bitand,
    BitAndAssign,
    bitand_assign,
    "The intersection: the squares in both sets.",
    |left, right| left & right
);
set_operator!(
    BitOr,
    bitor,
    BitOrAssign,
    bitor_assign,
    "The union: the squares in either set.",
    |left, right| left | right
);
set_operator!(
    BitXor,
    bitxor,
    BitXorAssign,
    bitxor_assign,
    "The symmetric difference: the squares in exactly one of the sets.",
    |left, right| left ^ right
);
set_operator!(
    Sub,
    sub,
    SubAssign,
    sub_assign,
    "The difference: the squares of the first set that are not in the second.",
    |left, right| left & !right
);

impl core::ops::Not for Bitboard {
    type Output = Bitboard;

    /// The complement: the squares not in the set.
    fn not(self) -> Bitboard {
        Bitboard(!self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::Bitboard;
    use crate::random::Xorshift;
    use crate::{File, Rank, Square};

    fn holds_exactly(set: Bitboard, squares: &[Square]) {
        for square in Square::ALL {
            assert_eq!(set.contains(square), squares.contains(&square), "{square}");
        }
        assert_eq!(set.count() as usize, squares.len());
    }

    #[test]
    fn the_empty_set_holds_no_square_and_the_full_set_all() {
        holds_exactly(Bitboard::EMPTY, &[]);
        holds_exactly(Bitboard::FULL, &Square::ALL);
        assert!(Bitboard::EMPTY.is_empty());
        assert!(!Bitboard::FULL.is_empty());
        assert_eq!(Bitboard::default(), Bitboard::EMPTY);
    }

    #[test]
    fn the_edge_files_and_ranks_hold_their_eight_squares() {
        holds_exactly(
            Bitboard::from_file(File::A),
            &[
                Square::A1,
                Square::A2,
                Square::A3,
                Square::A4,
                Square::A5,
                Square::A6,
                Square::A7,
                Square::A8,
            ],
        );
        holds_exactly(
            Bitboard::from_file(File::H),
            &[
                Square::H1,
                Square::H2,
                Square::H3,
                Square::H4,
                Square::H5,
                Square::H6,
                Square::H7,
                Square::H8,
            ],
        );
        holds_exactly(
            Bitboard::from_rank(Rank::First),
            &[
                Square::A1,
                Square::B1,
                Square::C1,
                Square::D1,
                Square::E1,
                Square::F1,
                Square::G1,
                Square::H1,
            ],
        );
        holds_exactly(
            Bitboard::from_rank(Rank::Eighth),
            &[
                Square::A8,
                Square::B8,
                Square::C8,
                Square::D8,
                Square::E8,
                Square::F8,
                Square::G8,
                Square::H8,
            ],
        );
    }

    #[test]
    fn every_file_and_rank_holds_the_squares_on_it() {
        for file in File::ALL {
            let squares: Vec<Square> = Square::ALL.into_iter().filter(|square| square.file() == file).collect();
            holds_exactly(Bitboard::from_file(file), &squares);
        }
        for rank in Rank::ALL {
            let squares: Vec<Square> = Square::ALL.into_iter().filter(|square| square.rank() == rank).collect();
            holds_exactly(Bitboard::from_rank(rank), &squares);
        }
    }

    #[test]
    fn each_half_holds_four_ranks() {
        let white: Vec<Square> = Square::ALL
            .into_iter()
            .filter(|square| square.rank() <= Rank::Fourth)
            .collect();
        let black: Vec<Square> = Square::ALL
            .into_iter()
            .filter(|square| square.rank() >= Rank::Fifth)
            .collect();
        holds_exactly(Bitboard::WHITE_HALF, &white);
        holds_exactly(Bitboard::BLACK_HALF, &black);
    }

    #[test]
    fn a_square_is_inserted_and_removed() {
        let mut set = Bitboard::EMPTY;
        set.insert(Square::E4);
        set.insert(Square::E4);
        set.insert(Square::H8);
        holds_exactly(set, &[Square::E4, Square::H8]);
        set.remove(Square::E4);
        set.remove(Square::A1);
        holds_exactly(set, &[Square::H8]);
    }

    #[test]
    fn with_and_without_return_a_changed_copy() {
        let set = Bitboard::EMPTY.with(Square::C3).with(Square::F7);
        holds_exactly(set, &[Square::C3, Square::F7]);
        holds_exactly(set.without(Square::C3), &[Square::F7]);
        holds_exactly(set.without(Square::D4), &[Square::C3, Square::F7]);
        holds_exactly(Bitboard::from(Square::G2), &[Square::G2]);
    }

    #[test]
    fn first_is_the_lowest_square() {
        assert_eq!(Bitboard::EMPTY.first(), None);
        assert_eq!(
            Bitboard::EMPTY.with(Square::F7).with(Square::C3).first(),
            Some(Square::C3)
        );
        assert_eq!(Bitboard::FULL.first(), Some(Square::A1));
        assert_eq!(Bitboard::from(Square::H8).first(), Some(Square::H8));
    }

    #[test]
    fn debug_lists_the_square_names() {
        assert_eq!(format!("{:?}", Bitboard::EMPTY), "{}");
        assert_eq!(
            format!("{:?}", Bitboard::EMPTY.with(Square::E4).with(Square::A1)),
            "{a1, e4}"
        );
    }

    /// A random set of squares from `generator`, as the list of squares it holds.
    fn random_squares(generator: &mut Xorshift) -> Vec<Square> {
        let bits = generator.next() & generator.next();
        Square::ALL
            .into_iter()
            .filter(|square| bits >> square.index() & 1 == 1)
            .collect()
    }

    #[test]
    fn the_full_set_yields_every_square_from_a1_to_h8() {
        assert_eq!(Bitboard::FULL.into_iter().collect::<Vec<Square>>(), Square::ALL);
        assert_eq!(Bitboard::EMPTY.into_iter().next(), None);
    }

    #[test]
    fn a_set_yields_its_squares_in_ascending_order_and_knows_how_many_are_left() {
        let mut generator = Xorshift::new(0x9E37_79B9_7F4A_7C15);
        for _ in 0..1_000 {
            let squares = random_squares(&mut generator);
            let set: Bitboard = squares.iter().copied().collect();
            let mut iterator = set.into_iter();
            for (taken, square) in squares.iter().enumerate() {
                assert_eq!(iterator.len(), squares.len() - taken);
                assert_eq!(iterator.next(), Some(*square));
            }
            assert_eq!(iterator.len(), 0);
            assert_eq!(iterator.next(), None);
            assert_eq!(iterator.next(), None);
        }
    }

    #[test]
    fn collecting_squares_gives_the_set_of_them() {
        let mut generator = Xorshift::new(0x2545_F491_4F6C_DD1D);
        for _ in 0..1_000 {
            let squares = random_squares(&mut generator);
            let set: Bitboard = squares.iter().copied().collect();
            holds_exactly(set, &squares);
            assert_eq!(set.into_iter().collect::<Vec<Square>>(), squares);
            assert_eq!(set.into_iter().collect::<Bitboard>(), set);
        }
    }

    /// Whether `set` holds exactly the squares `model` marks.
    fn matches(set: Bitboard, model: &[bool; 64]) -> bool {
        Square::ALL
            .into_iter()
            .all(|square| set.contains(square) == model[usize::from(square.index())])
    }

    fn model_of(squares: &[Square]) -> [bool; 64] {
        let mut model = [false; 64];
        for square in squares {
            model[usize::from(square.index())] = true;
        }
        model
    }

    #[test]
    fn the_operators_are_the_set_operations() {
        let mut generator = Xorshift::new(0xD1B5_4A32_D192_ED03);
        for _ in 0..1_000 {
            let (left_squares, right_squares) = (random_squares(&mut generator), random_squares(&mut generator));
            let (left, right): (Bitboard, Bitboard) = (
                left_squares.iter().copied().collect(),
                right_squares.iter().copied().collect(),
            );
            let (left_model, right_model) = (model_of(&left_squares), model_of(&right_squares));
            let each = |operation: fn(bool, bool) -> bool| -> [bool; 64] {
                core::array::from_fn(|index| operation(left_model[index], right_model[index]))
            };
            let intersection = each(|left, right| left && right);
            let union = each(|left, right| left || right);
            let difference_either = each(|left, right| left != right);
            let difference = each(|left, right| left && !right);
            let complement = each(|left, _| !left);
            assert!(matches(left & right, &intersection));
            assert!(matches(left | right, &union));
            assert!(matches(left ^ right, &difference_either));
            assert!(matches(left - right, &difference));
            assert!(matches(!left, &complement));
            let mut assigned = left;
            assigned &= right;
            assert!(matches(assigned, &intersection));
            assigned = left;
            assigned |= right;
            assert!(matches(assigned, &union));
            assigned = left;
            assigned ^= right;
            assert!(matches(assigned, &difference_either));
            assigned = left;
            assigned -= right;
            assert!(matches(assigned, &difference));
        }
    }

    #[test]
    fn the_complement_of_the_empty_set_is_the_full_set() {
        assert_eq!(!Bitboard::EMPTY, Bitboard::FULL);
        assert_eq!(!Bitboard::FULL, Bitboard::EMPTY);
        assert_eq!(!Bitboard::WHITE_HALF, Bitboard::BLACK_HALF);
        assert_eq!(Bitboard::WHITE_HALF & Bitboard::BLACK_HALF, Bitboard::EMPTY);
        assert_eq!(Bitboard::WHITE_HALF | Bitboard::BLACK_HALF, Bitboard::FULL);
    }

    /// A square is dark when its file and rank, counted from 0, add up to an even number: a1 is dark, h1 light (FIDE Laws, Article 2.1).
    #[test]
    fn light_and_dark_squares_alternate_from_a_dark_a1() {
        for index in 0..64 {
            let square = Square::from_index(index).unwrap();
            let dark = (square.file().index() + square.rank().index()).is_multiple_of(2);
            assert_eq!(Bitboard::DARK_SQUARES.contains(square), dark, "{square}");
            assert_eq!(Bitboard::LIGHT_SQUARES.contains(square), !dark, "{square}");
        }
    }
}
