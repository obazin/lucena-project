//! The sets of moves a generation finds, and where it puts them.
//!
//! The rules find moves as sets: one piece and the squares it may go to, or pawns that all move by the same step. An [`Entry`] is such a set, and a [`SetSink`] takes each as it is found: a [`MoveList`](super::MoveList) keeps them, a walk gives their moves at once. So the generation is written once, whatever becomes of its moves.

use crate::{Bitboard, Role, Square};

/// What an entry's destinations are, as flags: plain moves (none), promotions (four moves a destination), an en passant capture, and moves of pawns whose origins are found from the destination by the entry's step. A king's entry holds its castlings too, as its moves of two files.
pub(super) const PLAIN: u8 = 0;
pub(super) const PROMOTING: u8 = 1;
pub(super) const TAKING_EN_PASSANT: u8 = 2;
pub(super) const STEPPING: u8 = 4;

/// One piece of the side to move and the squares it may go to, or pawns that all move by the same step: 16 bytes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Entry {
    pub(super) destinations: Bitboard,
    pub(super) origin: Square,
    pub(super) role: Role,
    pub(super) kind: u8,
    // For a stepping entry, the destination's index minus the origin's, modulo 256.
    pub(super) step: u8,
}

/// The value of the entries not in use: all zero bytes, so that a new list is cheap to make.
pub(super) const UNUSED: Entry = Entry {
    destinations: Bitboard::EMPTY,
    origin: Square::A1,
    role: Role::Pawn,
    kind: PLAIN,
    step: 0,
};

/// Takes the sets of moves a generation finds, one after the other.
pub(crate) trait SetSink {
    /// Takes one set, which holds a move.
    fn push(&mut self, entry: Entry);

    /// Takes the moves to `destinations`, when there are some.
    #[inline]
    fn push_set(&mut self, origin: Square, role: Role, destinations: Bitboard, kind: u8, step: u8) {
        if !destinations.is_empty() {
            self.push(Entry {
                destinations,
                origin,
                role,
                kind,
                step,
            });
        }
    }

    /// Takes the moves of the piece of `role` on `origin` to `destinations`; for the king, a move of two files is castling.
    #[inline]
    fn push_moves(&mut self, origin: Square, role: Role, destinations: Bitboard) {
        self.push_set(origin, role, destinations, PLAIN, 0);
    }

    /// Takes the pawn's moves from `origin` to `destinations` on the last rank, each as its four promotions.
    #[inline]
    fn push_promotions(&mut self, origin: Square, destinations: Bitboard) {
        self.push_set(origin, Role::Pawn, destinations, PROMOTING, 0);
    }

    /// Takes the moves of pawns to `destinations`, each from the square `step` indexes before it (8 for White's advance of one square, −8 for Black's).
    #[inline]
    fn push_pawn_moves(&mut self, destinations: Bitboard, step: i8) {
        self.push_set(Square::A1, Role::Pawn, destinations, STEPPING, step.cast_unsigned());
    }

    /// Takes the moves of pawns to `destinations` on the last rank, each from the square `step` indexes before it, and each as its four promotions.
    #[inline]
    fn push_pawn_promotions(&mut self, destinations: Bitboard, step: i8) {
        self.push_set(
            Square::A1,
            Role::Pawn,
            destinations,
            STEPPING | PROMOTING,
            step.cast_unsigned(),
        );
    }

    /// Takes the en passant capture of the pawn on `origin` to `destination`.
    #[inline]
    fn push_en_passant(&mut self, origin: Square, destination: Square) {
        self.push_set(
            origin,
            Role::Pawn,
            Bitboard::EMPTY.with(destination),
            TAKING_EN_PASSANT,
            0,
        );
    }
}
