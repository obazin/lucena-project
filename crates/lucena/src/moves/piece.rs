//! The legal moves of one piece as a small value: where the piece stands and the set of its destinations.
//!
//! [`PieceMoves`] is what the generation finds for one square, handed over as it is found, where a [`MoveList`](crate::MoveList) makes room for every piece. Each [`Move`] is built when it is asked for: what kind of move goes to a destination follows from the role, the two squares and the board.

use super::{Move, PROMOTIONS};
use crate::{Bitboard, Board, Rank, Role, Square};
use core::fmt::{self, Debug, Formatter};
use core::iter::FusedIterator;

/// The ranks a pawn promotes on: a pawn of either side reaches one of them only.
const LAST_RANKS: Bitboard = Bitboard::from_rank(Rank::First).union(Bitboard::from_rank(Rank::Eighth));

/// The legal moves of the piece on one square, as the set of its destinations: [`Position::legal_moves_from`](crate::Position::legal_moves_from) gives it.
///
/// It is `Copy` and holds no list: the moves are counted from the set, and each [`Move`] is built when it is walked. It borrows the position, from whose board the captured roles are read; [`Position::legal_moves_within`](crate::Position::legal_moves_within) gives a [`MoveList`](crate::MoveList), which stands alone. The order of the moves is unspecified.
///
/// ```
/// use lucena::{Position, Role, Square};
///
/// let position = Position::from_fen("r3k3/1P6/8/8/8/8/8/4K3 w - - 0 1")?;
/// let pawn = position.legal_moves_from(Square::B7);
/// assert_eq!(pawn.destinations().into_iter().collect::<Vec<_>>(), [Square::A8, Square::B8]);
/// assert_eq!(pawn.len(), 8, "each destination stands for four promotions");
/// assert_eq!(pawn.iter().filter(|found| found.capture() == Some(Role::Rook)).count(), 4);
/// # Ok::<(), lucena::FenError>(())
/// ```
#[derive(Clone, Copy)]
pub struct PieceMoves<'position> {
    board: &'position Board,
    destinations: Bitboard,
    origin: Square,
    // The role of the piece on the origin; without a destination, any role.
    role: Role,
}

impl<'position> PieceMoves<'position> {
    /// The moves of the piece of `role` on `origin` to `destinations`, on `board`.
    ///
    /// # Preconditions
    ///
    /// The destinations are those of legal moves; when there is one, a piece of `role` stands on `origin`.
    #[must_use]
    pub(crate) const fn new(
        board: &'position Board,
        origin: Square,
        role: Role,
        destinations: Bitboard,
    ) -> PieceMoves<'position> {
        PieceMoves {
            board,
            destinations,
            origin,
            role,
        }
    }

    /// The square asked for, which every move starts from.
    #[must_use]
    pub const fn origin(&self) -> Square {
        self.origin
    }

    /// The squares the piece may go to: the [`Move::destination`] of each move.
    ///
    /// A pawn's destination on the last rank stands for four moves, one per promotion, so there may be more moves than destinations. Castling is the king's destination, two files from its square; an en passant capture is the empty square the pawn passes over.
    #[must_use]
    pub const fn destinations(&self) -> Bitboard {
        self.destinations
    }

    /// The number of moves, counted without building them.
    #[must_use]
    pub const fn len(&self) -> usize {
        let count = self.destinations.count() as usize;
        if self.promotes() {
            count * PROMOTIONS.len()
        } else {
            count
        }
    }

    /// Whether there is no move: the square holds no piece of the side to move, or its piece cannot move legally.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.destinations.is_empty()
    }

    /// Whether `chess_move` is one of the moves: equal to it in every part, its captured role and its kind included.
    #[must_use]
    pub fn contains(&self, chess_move: Move) -> bool {
        self.find(chess_move.destination(), chess_move.promotion()) == Some(chess_move)
    }

    /// The moves, built one by one.
    pub const fn iter(&self) -> PieceMovesIterator<'position> {
        PieceMovesIterator {
            left: *self,
            promotion: 0,
        }
    }

    /// The move to `destination` promoting to `promotion`, when it is one of the moves: only that move is built.
    pub(crate) fn find(&self, destination: Square, promotion: Option<Role>) -> Option<Move> {
        if !self.destinations.contains(destination) {
            return None;
        }
        let promotion_fits = match promotion {
            None => !self.promotes(),
            Some(role) => self.promotes() && PROMOTIONS.contains(&role),
        };
        promotion_fits.then(|| self.build(destination, promotion))
    }

    /// The role of the piece on the origin; without a destination, any role.
    pub(super) const fn role(&self) -> Role {
        self.role
    }

    /// The destination of the pawn's en passant capture, when it is one of the moves: the one empty square a pawn leaves its file for.
    pub(super) fn en_passant_destination(&self) -> Option<Square> {
        (self.destinations - self.board.occupied() - Bitboard::from_file(self.origin.file())).first()
    }

    /// Whether the moves are promotions: a pawn reaches the last rank by all its moves or by none.
    pub(super) const fn promotes(&self) -> bool {
        matches!(self.role, Role::Pawn) && !self.destinations.intersection(LAST_RANKS).is_empty()
    }

    /// The move to `destination`, one of the destinations, promoting to `promotion`: castling when the king goes two files away, en passant when a pawn leaves its file for an empty square.
    #[inline]
    fn build(&self, destination: Square, promotion: Option<Role>) -> Move {
        let capture = self.board.role_at(destination);
        let files = self.origin.file().index().abs_diff(destination.file().index());
        match self.role {
            Role::King if files == 2 => Move::castling(self.origin, destination),
            Role::Pawn if files == 1 && capture.is_none() => Move::en_passant(self.origin, destination),
            role => Move::normal(self.origin, destination, role, capture, promotion),
        }
    }
}

/// The moves of a [`PieceMoves`], built one by one as it is iterated. Its `Debug` shows those left.
#[derive(Clone)]
#[must_use = "iterators are lazy and do nothing unless consumed"]
pub struct PieceMovesIterator<'position> {
    // The moves whose destination is not yet done with, and how many promotions the first of them has given.
    left: PieceMoves<'position>,
    promotion: usize,
}

impl Iterator for PieceMovesIterator<'_> {
    type Item = Move;

    fn next(&mut self) -> Option<Move> {
        let destination = self.left.destinations.first()?;
        let promotion = if self.left.promotes() {
            PROMOTIONS.get(self.promotion).copied()
        } else {
            None
        };
        let chess_move = self.left.build(destination, promotion);
        if promotion.is_some() && self.promotion + 1 < PROMOTIONS.len() {
            self.promotion += 1;
        } else {
            self.promotion = 0;
            self.left.destinations.remove(destination);
        }
        Some(chess_move)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let count = self.left.len().saturating_sub(self.promotion);
        (count, Some(count))
    }

    /// The moves `next` would give, what kind of moves the piece has looked at once and not at every move: `for_each`, `sum`, `count` and `last` go through here.
    #[inline]
    fn fold<Accumulated, Each>(self, initial: Accumulated, mut each: Each) -> Accumulated
    where
        Each: FnMut(Accumulated, Move) -> Accumulated,
    {
        let PieceMovesIterator { left, promotion } = self;
        let mut accumulated = initial;
        if left.promotes() {
            // The first destination may have given some of its promotions already.
            let mut given = promotion;
            for destination in left.destinations {
                for role in PROMOTIONS.into_iter().skip(given) {
                    accumulated = each(accumulated, left.build(destination, Some(role)));
                }
                given = 0;
            }
        } else if matches!(left.role, Role::King | Role::Pawn) {
            // Their castlings and en passant captures are told apart one by one.
            for destination in left.destinations {
                accumulated = each(accumulated, left.build(destination, None));
            }
        } else {
            for destination in left.destinations {
                let capture = left.board.role_at(destination);
                accumulated = each(
                    accumulated,
                    Move::normal(left.origin, destination, left.role, capture, None),
                );
            }
        }
        accumulated
    }
}

impl ExactSizeIterator for PieceMovesIterator<'_> {}

impl FusedIterator for PieceMovesIterator<'_> {}

impl<'position> IntoIterator for PieceMoves<'position> {
    type Item = Move;
    type IntoIter = PieceMovesIterator<'position>;

    fn into_iter(self) -> PieceMovesIterator<'position> {
        self.iter()
    }
}

impl<'position> IntoIterator for &PieceMoves<'position> {
    type Item = Move;
    type IntoIter = PieceMovesIterator<'position>;

    fn into_iter(self) -> PieceMovesIterator<'position> {
        self.iter()
    }
}

impl Debug for PieceMovesIterator<'_> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.debug_list().entries(self.clone()).finish()
    }
}

impl Debug for PieceMoves<'_> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.debug_list().entries(self.iter()).finish()
    }
}

#[cfg(test)]
mod tests {
    use super::PieceMoves;
    use crate::{Move, Position, Role, Square};

    #[test]
    #[cfg(target_pointer_width = "64")]
    fn the_moves_of_a_piece_are_a_small_value() {
        assert_eq!(size_of::<PieceMoves>(), 24);
    }

    /// Walked by `next`, by `for_each`, or by `next` up to any move and `for_each` after it, the iterator gives the same moves in the same order, and says exactly how many are left after each.
    #[test]
    fn the_iterator_gives_the_same_moves_however_it_is_walked() {
        // The origin and the number of its moves: promotions with and without capture, castlings on both sides, en passant beside an advance, a queen in the open and one that may capture, a square without a piece.
        for (fen, origin, count) in [
            ("r1n1k3/1P6/8/8/8/8/8/4K3 w - - 0 1", Square::B7, 12),
            ("r3k2r/8/8/8/8/8/8/R3K2R b KQkq - 0 1", Square::E8, 7),
            ("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1", Square::E5, 2),
            ("4k3/8/8/3Q4/8/8/8/K7 w - - 0 1", Square::D5, 27),
            ("4k3/8/8/3Q2r1/8/8/8/K7 w - - 0 1", Square::D5, 26),
            ("4k3/8/8/3Q4/8/8/8/K7 w - - 0 1", Square::D4, 0),
        ] {
            let position = Position::from_fen(fen).expect(fen);
            let moves = position.legal_moves_from(origin);
            assert_eq!(moves.origin(), origin);
            assert_eq!(moves.len(), count, "{origin} in {fen}");
            let mut by_next = Vec::new();
            let mut walked = moves.iter();
            assert_eq!(walked.size_hint(), (count, Some(count)));
            while let Some(chess_move) = walked.next() {
                by_next.push(chess_move);
                let left = count - by_next.len();
                assert_eq!(walked.size_hint(), (left, Some(left)), "{origin} in {fen}");
            }
            assert_eq!(walked.next(), None);
            assert_eq!(by_next.len(), count, "{origin} in {fen}");
            for stop in 0..=count {
                let mut walked = moves.iter();
                let mut found: Vec<Move> = walked.by_ref().take(stop).collect();
                walked.for_each(|chess_move| found.push(chess_move));
                assert_eq!(found, by_next, "stopped after {stop} moves from {origin} in {fen}");
            }
            assert_eq!(moves.into_iter().collect::<Vec<_>>(), by_next);
            assert_eq!((&moves).into_iter().collect::<Vec<_>>(), by_next);
            assert_eq!(format!("{moves:?}"), format!("{by_next:?}"));
            let mut walked = moves.iter();
            walked.next();
            assert_eq!(
                format!("{walked:?}"),
                format!("{:?}", by_next.get(1..).unwrap_or_default()),
                "the moves left, from {origin} in {fen}"
            );
        }
    }

    /// A move is found by its destination and its promotion, and a move that differs in any part is not one of the moves.
    #[test]
    fn a_move_is_found_only_as_it_is() {
        let promoting = Position::from_fen("r3k3/1P6/8/8/8/8/8/4K3 w - - 0 1").unwrap();
        let pawn = promoting.legal_moves_from(Square::B7);
        let taking = Move::normal(Square::B7, Square::A8, Role::Pawn, Some(Role::Rook), Some(Role::Knight));
        assert_eq!(pawn.find(Square::A8, Some(Role::Knight)), Some(taking));
        assert!(pawn.contains(taking));
        for (destination, promotion) in [
            (Square::A8, None),
            (Square::A8, Some(Role::King)),
            (Square::A8, Some(Role::Pawn)),
            (Square::C8, Some(Role::Queen)),
        ] {
            assert_eq!(pawn.find(destination, promotion), None, "{destination} {promotion:?}");
        }
        let without_its_capture = Move::normal(Square::B7, Square::A8, Role::Pawn, None, Some(Role::Knight));
        assert!(!pawn.contains(without_its_capture));
        let king = promoting.legal_moves_from(Square::E1);
        assert_eq!(
            king.find(Square::E2, Some(Role::Queen)),
            None,
            "a king does not promote"
        );
        assert!(king.find(Square::E2, None).is_some());
    }
}
