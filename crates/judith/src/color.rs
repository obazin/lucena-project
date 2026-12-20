//! The two sides of a game of chess.

/// A side: White moves first, then the two sides alternate (FIDE Laws of Chess, Article 1.2).
///
/// `Color` names the side to move, the owner of a piece, and the side a rule is about.
///
/// ```
/// use judith::Color;
///
/// assert_eq!(Color::White.opposite(), Color::Black);
/// assert_eq!(!Color::Black, Color::White);
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum Color {
    /// The side that moves first, its pieces starting on ranks 1 and 2.
    White,
    /// The side that moves second, its pieces starting on ranks 7 and 8.
    Black,
}

impl Color {
    /// The side's place in tables indexed by colour: 0 for White, 1 for Black.
    #[must_use]
    pub(crate) const fn index(self) -> usize {
        self as usize
    }

    /// The other side: the opponent of `self`.
    #[must_use]
    pub const fn opposite(self) -> Color {
        match self {
            Color::White => Color::Black,
            Color::Black => Color::White,
        }
    }
}

impl core::ops::Not for Color {
    type Output = Color;

    /// The other side, as [`Color::opposite`].
    fn not(self) -> Color {
        self.opposite()
    }
}

#[cfg(test)]
mod tests {
    use super::Color;

    #[test]
    fn the_opposite_of_each_side_is_the_other() {
        assert_eq!(Color::White.opposite(), Color::Black);
        assert_eq!(Color::Black.opposite(), Color::White);
    }

    #[test]
    fn white_has_index_0_and_black_1() {
        assert_eq!((Color::White.index(), Color::Black.index()), (0, 1));
    }

    #[test]
    fn not_is_the_opposite() {
        for color in [Color::White, Color::Black] {
            assert_eq!(!color, color.opposite());
            assert_eq!(!!color, color);
        }
    }
}
