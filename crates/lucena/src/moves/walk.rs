//! The walk of a set of moves: each move built in turn, from what all the moves of the set share.
//!
//! What the moves share is settled once, when the set is reached ([`SetWalk::of`]), and each move then costs the same few instructions whatever its set: a caller's loop asks for the moves one by one, and what it asks again at every move it pays at every move. The role each move captures is read from [`RoleSets`].

use super::sets::{Entry, PROMOTING, STEPPING, SetSink, TAKING_EN_PASSANT};
use super::{Move, PROMOTIONS};
use crate::{Bitboard, Board, Role, Square};
use core::ops::ControlFlow;

/// The role standing on each square of a board, as three sets: a square is in the set of each bit its role has in [`role_bits`](super::role_bits), and in none when it is empty.
///
/// Reading a role takes no branch, where [`Board::role_at`] tests the role sets one after the other: which role stands on the next destination of a walk cannot be foreseen. The sets cost their unions first, so they serve a walk; one move alone reads its captured role from the board.
#[derive(Clone, Copy, Debug)]
pub(super) struct RoleSets([Bitboard; 3]);

impl RoleSets {
    /// The roles standing on `board`.
    #[inline]
    pub(super) fn of(board: &Board) -> RoleSets {
        let [pawns, knights, bishops, rooks, queens, kings] = [
            board.by_role(Role::Pawn),
            board.by_role(Role::Knight),
            board.by_role(Role::Bishop),
            board.by_role(Role::Rook),
            board.by_role(Role::Queen),
            board.by_role(Role::King),
        ];
        RoleSets([
            pawns | bishops | queens,
            knights | bishops | kings,
            rooks | queens | kings,
        ])
    }

    /// The bits, as [`role_bits`](super::role_bits) gives them, of the role standing on `square`.
    pub(super) const fn bits_at(self, square: Square) -> u8 {
        let [low, middle, high] = self.0;
        low.contains(square) as u8 | ((middle.contains(square) as u8) << 1) | ((high.contains(square) as u8) << 2)
    }

    /// What [`RoleSets::bits_at`] gives, an empty square told apart first by a branch: cheaper where the moves are asked for one by one, most of them to an empty square.
    #[inline]
    const fn bits_at_probably_empty(self, square: Square) -> u8 {
        let [low, middle, high] = self.0;
        if low.union(middle).union(high).contains(square) {
            self.bits_at(square)
        } else {
            0
        }
    }
}

/// The moves of one entry left to walk, with what they share.
#[derive(Clone, Copy, Debug)]
pub(super) struct SetWalk {
    // The destinations not yet done with.
    destinations: Bitboard,
    // The origin of a move is `base` plus the part of its destination's index that `mask` keeps, modulo 256: all of it for pawns that move by one step, none for a piece on its square.
    base: u8,
    mask: u8,
    role: Role,
    kind: u8,
    // Whether a move needs more than its squares, its role and its capture: a promotion, an en passant capture, or a king's move, which may be castling.
    is_special: bool,
    // How many promotions the first destination has given.
    promotion: u8,
}

impl SetWalk {
    /// The walk of every move of `entry`.
    #[inline]
    pub(super) const fn of(entry: Entry) -> SetWalk {
        let (base, mask) = if entry.kind & STEPPING == 0 {
            (entry.origin.index(), 0)
        } else {
            (entry.step.wrapping_neg(), u8::MAX)
        };
        SetWalk {
            destinations: entry.destinations,
            base,
            mask,
            role: entry.role,
            kind: entry.kind,
            is_special: entry.kind & !STEPPING != 0 || matches!(entry.role, Role::King),
            promotion: 0,
        }
    }

    /// Whether every move has been given.
    #[inline]
    pub(super) const fn is_done(&self) -> bool {
        self.destinations.is_empty()
    }

    /// The number of moves not yet given.
    pub(super) const fn len(&self) -> usize {
        let count = self.destinations.count() as usize;
        if self.kind & PROMOTING == 0 {
            count
        } else {
            (count * PROMOTIONS.len()).saturating_sub(self.promotion as usize)
        }
    }

    /// The next move, its captured role read from `roles`.
    #[expect(
        clippy::inline_always,
        reason = "a call at every move keeps the walk in memory, where a `for` loop is slower than before its kind was settled once (just bench)"
    )]
    #[inline(always)]
    pub(super) fn next(&mut self, roles: RoleSets) -> Option<Move> {
        let destination = self.destinations.first()?;
        let origin = Square::from_index_modulo(self.base.wrapping_add(destination.index() & self.mask));
        let captured = roles.bits_at_probably_empty(destination);
        if self.is_special {
            return Some(self.next_special(origin, destination, captured));
        }
        self.destinations.remove(destination);
        Some(Move::capturing_bits(origin, destination, self.role, captured, None))
    }

    /// `each` applied to the moves not yet given, in the order of [`SetWalk::next`], what kind of set they are of looked at once and not at every move.
    #[inline]
    pub(super) fn fold<Accumulated>(
        mut self,
        roles: RoleSets,
        mut accumulated: Accumulated,
        each: &mut impl FnMut(Accumulated, Move) -> Accumulated,
    ) -> Accumulated {
        if self.is_special {
            while let Some(chess_move) = self.next(roles) {
                accumulated = each(accumulated, chess_move);
            }
        } else if self.mask == 0 {
            let origin = Square::from_index_modulo(self.base);
            for destination in self.destinations {
                let captured = roles.bits_at(destination);
                accumulated = each(
                    accumulated,
                    Move::capturing_bits(origin, destination, self.role, captured, None),
                );
            }
        } else {
            for destination in self.destinations {
                let origin = Square::from_index_modulo(self.base.wrapping_add(destination.index()));
                let captured = roles.bits_at(destination);
                accumulated = each(
                    accumulated,
                    Move::capturing_bits(origin, destination, Role::Pawn, captured, None),
                );
            }
        }
        accumulated
    }

    /// The next move of a set whose moves need more than their squares, from `origin` to `destination`.
    #[inline]
    fn next_special(&mut self, origin: Square, destination: Square, captured: u8) -> Move {
        if self.kind & PROMOTING != 0 {
            let promotion = PROMOTIONS.get(usize::from(self.promotion)).copied();
            self.promotion += 1;
            if usize::from(self.promotion) == PROMOTIONS.len() {
                self.promotion = 0;
                self.destinations.remove(destination);
            }
            return Move::capturing_bits(origin, destination, Role::Pawn, captured, promotion);
        }
        self.destinations.remove(destination);
        if self.kind == TAKING_EN_PASSANT {
            Move::en_passant(origin, destination)
        } else if origin.file().index().abs_diff(destination.file().index()) == 2 {
            Move::castling(origin, destination)
        } else {
            Move::capturing_bits(origin, destination, self.role, captured, None)
        }
    }
}

/// Gives the moves of each set it takes to a function, until one is answered with a `Break`; the sets after it are dropped.
pub(crate) struct MoveGiver<Each, Break> {
    each: Each,
    roles: RoleSets,
    answer: ControlFlow<Break>,
}

impl<Each: FnMut(Move) -> ControlFlow<Break>, Break> MoveGiver<Each, Break> {
    /// Gives to `each` the moves played on `board`.
    #[inline]
    pub(crate) fn new(board: &Board, each: Each) -> MoveGiver<Each, Break> {
        MoveGiver {
            each,
            roles: RoleSets::of(board),
            answer: ControlFlow::Continue(()),
        }
    }

    /// The `Break` a move was answered with, or `Continue` when none was.
    #[inline]
    pub(crate) fn answer(self) -> ControlFlow<Break> {
        self.answer
    }
}

impl<Each: FnMut(Move) -> ControlFlow<Break>, Break> SetSink for MoveGiver<Each, Break> {
    #[inline]
    fn push(&mut self, entry: Entry) {
        if self.answer.is_break() {
            return;
        }
        let mut set = SetWalk::of(entry);
        while let Some(chess_move) = set.next(self.roles) {
            self.answer = (self.each)(chess_move);
            if self.answer.is_break() {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::RoleSets;
    use crate::moves::role_from_bits;
    use crate::random::{Xorshift, random_setup};
    use crate::{Piece, Role, Square};

    /// On random boards, the three sets give on every square the role of the piece the board gives there.
    #[test]
    fn the_role_sets_give_the_role_on_every_square() {
        let mut generator = Xorshift::new(0x05E7_0000_0000_0056);
        let mut met = [0; 7];
        for _ in 0..1_000 {
            let board = random_setup(&mut generator).board();
            let sets = RoleSets::of(&board);
            for square in Square::ALL {
                let expected = board.piece_at(square).map(Piece::role);
                assert_eq!(role_from_bits(sets.bits_at(square)), expected, "{square} on {board:?}");
                assert_eq!(
                    sets.bits_at_probably_empty(square),
                    sets.bits_at(square),
                    "{square} on {board:?}"
                );
                met[expected.map_or(6, Role::index)] += 1;
            }
        }
        assert!(
            met.iter().all(|count| *count > 0),
            "every role and an empty square: {met:?}"
        );
    }
}
