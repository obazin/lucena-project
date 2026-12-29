//! The board: which piece stands on each square.
//!
//! A board is an arrangement of pieces and nothing more: no side to move, no castling rights, no move counters. It holds any arrangement, so that a setup can be written square by square; whether the arrangement can arise in a game is not the board's concern.

use crate::{Bitboard, Color, File, Material, Piece, Rank, Role, Square};

/// The pieces on the 64 squares.
///
/// A board answers which piece stands on a square, and which squares hold the pieces of a colour, of a role or both. It is `Copy`: changing a copy leaves the original as it was.
///
/// ```
/// use lucena::{Board, Color, Piece, Role, Square};
///
/// let mut board = Board::starting();
/// assert_eq!(board.piece_at(Square::E1), Some(Piece::new(Color::White, Role::King)));
/// assert_eq!(board.by_role(Role::Pawn).count(), 16);
/// assert_eq!(board.occupied().count(), 32);
///
/// assert_eq!(board.remove_piece(Square::E2), Some(Piece::new(Color::White, Role::Pawn)));
/// board.set_piece(Square::E4, Piece::new(Color::White, Role::Pawn));
/// assert_eq!(board.piece_at(Square::E2), None);
/// assert!(board.by_color(Color::White).contains(Square::E4));
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Board {
    // The occupied squares, White's squares, then the squares of each role. Black's squares are the occupied ones that are not White's; the role sets are disjoint and their union is the occupied squares, so two boards are equal exactly when their arrangements are. The occupied squares are read on nearly every question the board answers, and a piece moved changes two fixed sets and one role set: both cost less than two colour sets would.
    occupied: Bitboard,
    white: Bitboard,
    by_role: [Bitboard; 6],
}

impl Board {
    /// The board with no piece on it.
    #[must_use]
    pub const fn empty() -> Board {
        Board {
            occupied: Bitboard::EMPTY,
            white: Bitboard::EMPTY,
            by_role: [Bitboard::EMPTY; 6],
        }
    }

    /// The arrangement at the start of a game (FIDE Laws of Chess, Article 2.3): White's pieces on ranks 1 and 2, Black's on ranks 7 and 8, each king on the e-file and each queen on the d-file.
    #[must_use]
    pub const fn starting() -> Board {
        let back_ranks = Bitboard::from_rank(Rank::First).union(Bitboard::from_rank(Rank::Eighth));
        let white = Bitboard::from_rank(Rank::First).union(Bitboard::from_rank(Rank::Second));
        let black = Bitboard::from_rank(Rank::Seventh).union(Bitboard::from_rank(Rank::Eighth));
        Board {
            occupied: white.union(black),
            white,
            by_role: [
                Bitboard::from_rank(Rank::Second).union(Bitboard::from_rank(Rank::Seventh)),
                back_ranks.intersection(two_files(File::B, File::G)),
                back_ranks.intersection(two_files(File::C, File::F)),
                back_ranks.intersection(two_files(File::A, File::H)),
                back_ranks.intersection(Bitboard::from_file(File::D)),
                back_ranks.intersection(Bitboard::from_file(File::E)),
            ],
        }
    }

    /// The role of the piece on `square`, or `None` when it is empty: the role sets alone, without the colour.
    #[must_use]
    pub(crate) const fn role_at(&self, square: Square) -> Option<Role> {
        if !self.occupied.contains(square) {
            return None;
        }
        let mut index = 0;
        while index < Role::ALL.len() {
            if self.by_role[index].contains(square) {
                return Some(Role::ALL[index]);
            }
            index += 1;
        }
        None
    }

    /// The piece on `square`, or `None` when it is empty.
    #[must_use]
    pub const fn piece_at(&self, square: Square) -> Option<Piece> {
        let Some(role) = self.role_at(square) else {
            // An occupied square with no role is reached only on a board whose sets disagree, which the changes never make: this fails in debug builds.
            debug_assert!(!self.occupied.contains(square), "an occupied square has no role");
            return None;
        };
        let color = if self.white.contains(square) {
            Color::White
        } else {
            Color::Black
        };
        Some(Piece::new(color, role))
    }

    /// The squares of the pieces of `color`.
    #[must_use]
    pub const fn by_color(&self, color: Color) -> Bitboard {
        // White's squares are a subset of the occupied ones, so Black's are their exclusive or: the colour selects it without a branch.
        let black_mask = 0u64.wrapping_sub(color.index() as u64);
        Bitboard::from_bits(self.white.bits() ^ (self.occupied.bits() & black_mask))
    }

    /// The squares of the pieces of `role`, of either colour.
    #[must_use]
    pub const fn by_role(&self, role: Role) -> Bitboard {
        self.by_role[role.index()]
    }

    /// The squares of `piece`: its role, of its colour.
    #[must_use]
    pub const fn by_piece(&self, piece: Piece) -> Bitboard {
        self.by_color(piece.color()).intersection(self.by_role(piece.role()))
    }

    /// The squares that hold a piece.
    #[must_use]
    pub const fn occupied(&self) -> Bitboard {
        self.occupied
    }

    /// How many pieces of each role each side has.
    #[must_use]
    pub const fn material(&self) -> Material {
        Material::of(self)
    }

    /// Puts `piece` on `square`, replacing whatever stood there.
    pub const fn set_piece(&mut self, square: Square, piece: Piece) {
        self.remove_piece(square);
        self.put_piece(square, piece);
    }

    /// Takes the piece off `square` and returns it, or returns `None` and changes nothing when the square is empty.
    pub const fn remove_piece(&mut self, square: Square) -> Option<Piece> {
        let Some(piece) = self.piece_at(square) else {
            return None;
        };
        self.take_piece(square, piece);
        Some(piece)
    }

    /// Puts `piece` on `square`, which is empty: the move that frees it is known, so the square is not looked up.
    pub(crate) const fn put_piece(&mut self, square: Square, piece: Piece) {
        debug_assert!(!self.occupied.contains(square), "the square is empty");
        self.occupied.insert(square);
        if matches!(piece.color(), Color::White) {
            self.white.insert(square);
        }
        self.by_role[piece.role().index()].insert(square);
    }

    /// Takes `piece` off `square`, where it stands: the move knows which piece it moves or takes, so the square is not looked up.
    pub(crate) const fn take_piece(&mut self, square: Square, piece: Piece) {
        debug_assert!(self.by_piece(piece).contains(square), "the piece stands on the square");
        self.occupied.remove(square);
        self.white.remove(square);
        self.by_role[piece.role().index()].remove(square);
    }
}

impl core::fmt::Debug for Board {
    /// The pieces by square, from a1 to h8: `{e1: Piece { color: White, role: King }, …}`.
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter
            .debug_map()
            .entries(
                self.occupied()
                    .into_iter()
                    .filter_map(|square| Some((square, self.piece_at(square)?))),
            )
            .finish()
    }
}

/// The squares of two files.
const fn two_files(first: File, second: File) -> Bitboard {
    Bitboard::from_file(first).union(Bitboard::from_file(second))
}

#[cfg(test)]
mod tests {
    use super::Board;
    use crate::random::Xorshift;
    use crate::{Bitboard, Color, Piece, Role, Square};

    const COLORS: [Color; 2] = [Color::White, Color::Black];

    /// The twelve pieces, White's from the pawn to the king, then Black's.
    fn pieces() -> impl Iterator<Item = Piece> {
        COLORS
            .into_iter()
            .flat_map(|color| Role::ALL.into_iter().map(move |role| Piece::new(color, role)))
    }

    /// The arrangement at the start of a game, written by hand from FIDE Laws of Chess, Article 2.3, rank 8 first as a diagram is read: an uppercase letter is a white piece, a lowercase one a black piece, a dot an empty square.
    const STARTING: [&str; 8] = [
        "rnbqkbnr", //
        "pppppppp", //
        "........", //
        "........", //
        "........", //
        "........", //
        "PPPPPPPP", //
        "RNBQKBNR", //
    ];

    fn starting_model() -> [Option<Piece>; 64] {
        Square::ALL.map(|square| {
            let row = STARTING[7 - usize::from(square.rank().index())].as_bytes();
            Piece::from_fen_letter(char::from(row[usize::from(square.file().index())]))
        })
    }

    /// The squares of `model` whose piece passes `test`.
    fn squares_where(model: &[Option<Piece>; 64], test: impl Fn(Piece) -> bool) -> Bitboard {
        Square::ALL
            .into_iter()
            .filter(|square| model[usize::from(square.index())].is_some_and(&test))
            .collect()
    }

    /// Every query of `board` answers as the 64-square `model` does.
    fn assert_matches(board: &Board, model: &[Option<Piece>; 64]) {
        for square in Square::ALL {
            assert_eq!(board.piece_at(square), model[usize::from(square.index())], "{square}");
        }
        assert_eq!(board.occupied(), squares_where(model, |_| true));
        for color in COLORS {
            assert_eq!(
                board.by_color(color),
                squares_where(model, |piece| piece.color() == color),
                "{color:?}"
            );
        }
        for role in Role::ALL {
            assert_eq!(
                board.by_role(role),
                squares_where(model, |piece| piece.role() == role),
                "{role:?}"
            );
        }
        let material = board.material();
        for piece in pieces() {
            assert_eq!(
                board.by_piece(piece),
                squares_where(model, |other| other == piece),
                "{piece:?}"
            );
            let count = model.iter().filter(|entry| **entry == Some(piece)).count();
            assert_eq!(
                usize::from(material.count(piece.color(), piece.role())),
                count,
                "{piece:?}"
            );
        }
    }

    #[test]
    fn the_starting_board_holds_the_pieces_of_article_2_3() {
        assert_matches(&Board::starting(), &starting_model());
        assert_eq!(Board::starting().occupied().count(), 32);
    }

    #[test]
    fn the_empty_board_holds_nothing() {
        assert_matches(&Board::empty(), &[None; 64]);
    }

    #[test]
    fn placements_and_removals_answer_as_a_model_of_the_64_squares() {
        let pieces: Vec<Piece> = pieces().collect();
        let mut generator = Xorshift::new(0xB0A2_D5EE_D0F1_2345);
        let mut board = Board::empty();
        let mut model = [None; 64];
        for _ in 0..10_000 {
            let square = Square::ALL[generator.below(64)];
            let entry = &mut model[usize::from(square.index())];
            // One change in three is a removal, so the board fills and empties in turn.
            if generator.below(3) == 0 {
                assert_eq!(board.remove_piece(square), entry.take(), "removing from {square}");
            } else {
                let piece = pieces[generator.below(pieces.len())];
                board.set_piece(square, piece);
                *entry = Some(piece);
            }
            assert_matches(&board, &model);
        }
    }

    #[test]
    fn a_replaced_piece_leaves_no_trace() {
        let mut board = Board::empty();
        board.set_piece(Square::E4, Piece::new(Color::White, Role::Knight));
        board.set_piece(Square::E4, Piece::new(Color::Black, Role::Queen));
        assert_eq!(board.piece_at(Square::E4), Some(Piece::new(Color::Black, Role::Queen)));
        assert!(!board.by_color(Color::White).contains(Square::E4));
        assert!(!board.by_role(Role::Knight).contains(Square::E4));
        assert!(board.by_piece(Piece::new(Color::White, Role::Knight)).is_empty());
        assert_eq!(board.occupied(), Bitboard::EMPTY.with(Square::E4));
    }

    #[test]
    fn removing_from_an_empty_square_gives_nothing_and_changes_nothing() {
        let mut board = Board::starting();
        assert_eq!(board.remove_piece(Square::E4), None);
        assert_eq!(board, Board::starting());
    }

    #[test]
    fn boards_are_equal_when_their_arrangements_are() {
        let (white_king, black_king) = (
            Piece::new(Color::White, Role::King),
            Piece::new(Color::Black, Role::King),
        );
        let mut first = Board::empty();
        first.set_piece(Square::E1, white_king);
        first.set_piece(Square::E8, black_king);
        let mut second = Board::empty();
        second.set_piece(Square::E8, black_king);
        second.set_piece(Square::A1, white_king);
        assert_ne!(first, second);
        second.set_piece(Square::E1, white_king);
        assert_eq!(second.remove_piece(Square::A1), Some(white_king));
        assert_eq!(first, second);
    }

    /// An occupied square with no role cannot be made through the API; if a change ever made one, debug builds say so instead of reporting an occupied square as empty.
    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "an occupied square has no role")]
    fn an_occupied_square_with_no_role_is_caught_in_debug_builds() {
        let broken = Board {
            occupied: Bitboard::EMPTY.with(Square::E4),
            white: Bitboard::EMPTY.with(Square::E4),
            by_role: [Bitboard::EMPTY; 6],
        };
        let _ = broken.piece_at(Square::E4);
    }

    #[test]
    fn a_board_is_debugged_as_its_pieces_by_square() {
        let mut board = Board::empty();
        assert_eq!(format!("{board:?}"), "{}");
        board.set_piece(Square::E8, Piece::new(Color::Black, Role::King));
        board.set_piece(Square::E1, Piece::new(Color::White, Role::King));
        assert_eq!(
            format!("{board:?}"),
            "{e1: Piece { color: White, role: King }, e8: Piece { color: Black, role: King }}"
        );
    }

    /// Taking a known piece off and putting one down gives the board that removing and setting give, on random boards.
    #[test]
    fn take_and_put_agree_with_remove_and_set() {
        let mut generator = crate::random::Xorshift::new(0x7A4E_0000_0000_0017);
        for _ in 0..2_000 {
            let board = crate::random::random_setup(&mut generator).board();
            for square in board.occupied() {
                let piece = board.piece_at(square).unwrap();
                let mut taken = board;
                taken.take_piece(square, piece);
                let mut removed = board;
                assert_eq!(removed.remove_piece(square), Some(piece));
                assert_eq!(taken, removed);
                let mut put = taken;
                put.put_piece(square, piece);
                assert_eq!(put, board);
            }
        }
    }
}
