//! The material of each side: how many pieces of each role it has.
//!
//! The count is what rules about material read: whether a side has a piece besides its king, two knights against a lone king. It also rules out the materials a game cannot lead to, or hardly can, which lets a search of games stop early. It is a count only: what a piece is worth belongs to an engine, not to the rules.

use crate::{Board, Color, Piece, Role};

/// How many pieces more, both sides together, a later position may have before a search takes it as out of reach ([`Material::has_too_few_pieces_for`]).
const PIECES_WITHIN_REACH: u8 = 3;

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

    /// How many pieces the side `color` has as players count them: its knights, bishops, rooks and queens, neither its king nor its pawns.
    #[must_use]
    pub const fn piece_count(self, color: Color) -> u8 {
        self.count(color, Role::Knight)
            + self.count(color, Role::Bishop)
            + self.count(color, Role::Rook)
            + self.count(color, Role::Queen)
    }

    /// Whether a side has fewer pawns here than in `later`: no game leads from this material to that one, since no move adds a pawn.
    #[must_use]
    pub const fn has_too_few_pawns_for(self, later: Material) -> bool {
        self.count(Color::White, Role::Pawn) < later.count(Color::White, Role::Pawn)
            || self.count(Color::Black, Role::Pawn) < later.count(Color::Black, Role::Pawn)
    }

    /// Whether `later` has over three pieces more than this material, both sides together, so that a game is unlikely to lead there. Promotions alone add pieces, and more than three are rare but legal: this is a heuristic for a search, not a rule.
    #[must_use]
    pub const fn has_too_few_pieces_for(self, later: Material) -> bool {
        let pieces = self.piece_count(Color::White) + self.piece_count(Color::Black);
        let later_pieces = later.piece_count(Color::White) + later.piece_count(Color::Black);
        later_pieces > pieces + PIECES_WITHIN_REACH
    }
}

#[cfg(test)]
mod tests {
    use crate::{Board, Color, Material, Piece, Position, Role, Square};

    fn material(fen: &str) -> Material {
        Position::from_fen_lenient(fen).unwrap().board().material()
    }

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

    #[test]
    fn the_pieces_leave_out_the_king_and_the_pawns() {
        let endgame = material("6k1/1B3ppp/8/P1n2P2/6P1/2B4P/KPr5/8 b - - 0 33");
        assert_eq!(endgame.piece_count(Color::White), 2);
        assert_eq!(endgame.piece_count(Color::Black), 2);
        assert_eq!(Board::starting().material().piece_count(Color::White), 7);
        assert_eq!(Board::starting().material().piece_count(Color::Black), 7);
    }

    /// Anand - Vachier-Lagrave, London Chess Classic 2016, after move 33: an opening can lead there, and it cannot lead back to an opening.
    #[test]
    fn a_material_is_out_of_reach_of_one_with_too_few_pawns_or_pieces() {
        let endgame = material("6k1/1B3ppp/8/P1n2P2/6P1/2B4P/KPr5/8 b - - 0 33");
        let opening = material("rnbqkbnr/pp1ppppp/8/2p5/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2");
        assert!(endgame.has_too_few_pawns_for(opening) && endgame.has_too_few_pieces_for(opening));
        assert!(!opening.has_too_few_pawns_for(endgame) && !opening.has_too_few_pieces_for(endgame));
    }

    #[test]
    fn a_pawn_missing_on_either_side_is_enough() {
        let starting = Board::starting().material();
        for square in [Square::A2, Square::A7] {
            let mut board = Board::starting();
            board.remove_piece(square);
            assert!(board.material().has_too_few_pawns_for(starting), "{square}");
            assert!(!starting.has_too_few_pawns_for(board.material()), "{square}");
        }
        assert!(!starting.has_too_few_pawns_for(starting));
    }

    /// Each side's pawns are compared apart: fifteen pawns do not lead to fifteen others.
    #[test]
    fn a_pawn_of_one_side_does_not_make_up_for_one_of_the_other() {
        let without = |square| {
            let mut board = Board::starting();
            board.remove_piece(square);
            board.material()
        };
        assert!(without(Square::A2).has_too_few_pawns_for(without(Square::A7)));
        assert!(without(Square::A7).has_too_few_pawns_for(without(Square::A2)));
    }

    /// Three pieces more are within reach of promotions, four are taken as out of it, whichever side has them.
    #[test]
    fn more_than_three_pieces_missing_are_too_many() {
        let queen = |color| Piece::new(color, Role::Queen);
        let mut board = Board::empty();
        for (square, color) in [
            (Square::A1, Color::White),
            (Square::B1, Color::White),
            (Square::C1, Color::Black),
        ] {
            board.set_piece(square, queen(color));
        }
        let none = Board::empty().material();
        assert!(!none.has_too_few_pieces_for(board.material()));
        board.set_piece(Square::D1, queen(Color::Black));
        assert!(none.has_too_few_pieces_for(board.material()));
    }
}
