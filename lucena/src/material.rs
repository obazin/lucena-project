//! The material of each side: how many pieces of each role it has.
//!
//! The count is what rules about material read: whether a side has a piece besides its king, two knights against a lone king. It is a count only: what a piece is worth belongs to an engine, not to the rules.

use crate::{Board, Color, Piece, Role};

/// How many pieces of each role each side has on a board, from [`Board::material`].
///
/// ```
/// use lucena::{Board, Color, Role, Square};
///
/// let mut board = Board::starting();
/// board.remove_piece(Square::D8);
/// let material = board.material();
/// assert_eq!(material.count(Color::White, Role::Queen), 1);
/// assert_eq!(material.count(Color::Black, Role::Queen), 0);
/// assert_eq!(material.count(Color::Black, Role::Pawn), 8);
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Material {
    // The counts of each colour, by role from the pawn to the king.
    counts: [[u8; 6]; 2],
}

impl Material {
    /// The material on `board`.
    #[expect(clippy::cast_possible_truncation, reason = "a count of squares is at most 64")]
    #[must_use]
    pub(crate) const fn of(board: &Board) -> Material {
        let mut counts = [[0; 6]; 2];
        let colors = [Color::White, Color::Black];
        let mut color_index = 0;
        while color_index < colors.len() {
            let mut role_index = 0;
            while role_index < Role::ALL.len() {
                counts[color_index][role_index] = board
                    .by_piece(Piece::new(colors[color_index], Role::ALL[role_index]))
                    .count() as u8;
                role_index += 1;
            }
            color_index += 1;
        }
        Material { counts }
    }

    /// How many pieces of `role` the side `color` has.
    #[must_use]
    pub const fn count(self, color: Color, role: Role) -> u8 {
        self.counts[color.index()][role.index()]
    }
}

#[cfg(test)]
mod tests {
    use crate::{Board, Color, Role};

    /// FIDE Laws of Chess, Article 2.3: each side starts with eight pawns, two knights, two bishops, two rooks, a queen and a king.
    #[test]
    fn each_side_starts_with_sixteen_pieces_of_article_2_3() {
        let material = Board::starting().material();
        for color in [Color::White, Color::Black] {
            let counts = Role::ALL.map(|role| material.count(color, role));
            assert_eq!(counts, [8, 2, 2, 2, 1, 1], "{color:?}");
        }
    }

    #[test]
    fn the_empty_board_has_no_material() {
        let material = Board::empty().material();
        for color in [Color::White, Color::Black] {
            for role in Role::ALL {
                assert_eq!(material.count(color, role), 0, "{color:?} {role:?}");
            }
        }
    }
}
