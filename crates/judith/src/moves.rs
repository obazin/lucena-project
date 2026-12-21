//! Moves: what a move does, as a position's legal moves give it.
//!
//! A [`Move`] says which piece goes from where to where, what it captures, what it promotes to, and whether it castles or takes en passant. Moves are made by a position's move generation only, so a move is always one that some position allows; whether it is legal in another position is what [`Position::is_legal`](crate::Position::is_legal) answers.

use core::fmt::{self, Debug, Formatter};
use core::ops::Deref;

use crate::{CastlingSide, File, Role, Square};

/// The kind of a move, in the top two bits of its detail byte.
const NORMAL: u8 = 0;
const EN_PASSANT: u8 = 1;
const CASTLING: u8 = 2;

/// Where each part of the detail byte lives: the captured role in bits 0 to 2, the promotion in bits 3 to 5, the kind in bits 6 and 7. A role is stored as its index plus one, 0 meaning none.
const PROMOTION_SHIFT: u8 = 3;
const KIND_SHIFT: u8 = 6;
const ROLE_MASK: u8 = 0b111;

/// A move of standard chess: a piece going from its origin to its destination, with what it captures and what it promotes to.
///
/// It is `Copy` and four bytes long. Castling is written as the king's move of two squares (e1 to g1 or c1, e8 to g8 or c8), its role `King`; the rook's move is implied. An en passant capture goes to the square the pawn passed over, and captures a pawn.
///
/// Moves come from [`Position::legal_moves`](crate::Position::legal_moves); there is no public constructor, so every move is one some position allows.
///
/// ```
/// use judith::{CastlingSide, Position, Role, Square};
///
/// let position = Position::from_fen("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1")?;
/// let castling = position
///     .legal_moves()
///     .iter()
///     .copied()
///     .find(|candidate| candidate.castling_side() == Some(CastlingSide::King));
/// let castling = castling.expect("White may castle kingside");
/// assert_eq!((castling.origin(), castling.destination()), (Square::E1, Square::G1));
/// assert_eq!(castling.role(), Role::King);
/// assert_eq!(castling.capture(), None);
/// # Ok::<(), judith::FenError>(())
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Move {
    origin: Square,
    destination: Square,
    role: Role,
    // The captured role, the promotion and the kind, packed as the constants above say.
    detail: u8,
}

/// A role stored in three bits: its index plus one, 0 for none.
const fn role_bits(role: Option<Role>) -> u8 {
    match role {
        #[expect(clippy::cast_possible_truncation, reason = "a role index is at most 5")]
        Some(role) => role.index() as u8 + 1,
        None => 0,
    }
}

/// The role three bits hold, or `None` for 0.
const fn role_from_bits(bits: u8) -> Option<Role> {
    match bits {
        1..=6 => Some(Role::ALL[bits as usize - 1]),
        _ => None,
    }
}

impl Move {
    /// A move other than castling and en passant: `role` goes from `origin` to `destination`, capturing `capture` and promoting to `promotion` when given.
    #[must_use]
    pub(crate) const fn normal(
        origin: Square,
        destination: Square,
        role: Role,
        capture: Option<Role>,
        promotion: Option<Role>,
    ) -> Move {
        Move {
            origin,
            destination,
            role,
            detail: role_bits(capture) | (role_bits(promotion) << PROMOTION_SHIFT) | (NORMAL << KIND_SHIFT),
        }
    }

    /// An en passant capture: the pawn on `origin` goes to `destination`, the square the captured pawn passed over.
    #[must_use]
    pub(crate) const fn en_passant(origin: Square, destination: Square) -> Move {
        Move {
            origin,
            destination,
            role: Role::Pawn,
            detail: role_bits(Some(Role::Pawn)) | (EN_PASSANT << KIND_SHIFT),
        }
    }

    /// Castling, as the king's move of two squares from `origin` to `destination`.
    #[must_use]
    pub(crate) const fn castling(origin: Square, destination: Square) -> Move {
        Move {
            origin,
            destination,
            role: Role::King,
            detail: CASTLING << KIND_SHIFT,
        }
    }
}

impl Move {
    /// The square the piece leaves; for castling, the king's square.
    #[must_use]
    pub const fn origin(self) -> Square {
        self.origin
    }

    /// The square the piece reaches; for castling, the king's, two squares from its origin.
    #[must_use]
    pub const fn destination(self) -> Square {
        self.destination
    }

    /// The role of the piece that moves, before any promotion; `King` for castling.
    #[must_use]
    pub const fn role(self) -> Role {
        self.role
    }

    /// The role a pawn promotes to, when the move is a promotion.
    #[must_use]
    pub const fn promotion(self) -> Option<Role> {
        role_from_bits((self.detail >> PROMOTION_SHIFT) & ROLE_MASK)
    }

    /// The role of the piece captured, when the move captures; `Some(Role::Pawn)` for en passant.
    #[must_use]
    pub const fn capture(self) -> Option<Role> {
        role_from_bits(self.detail & ROLE_MASK)
    }

    /// Whether the move captures a piece, en passant included.
    #[must_use]
    pub const fn is_capture(self) -> bool {
        self.capture().is_some()
    }

    /// Whether the move promotes a pawn.
    #[must_use]
    pub const fn is_promotion(self) -> bool {
        self.promotion().is_some()
    }

    /// Whether the move is an en passant capture.
    #[must_use]
    pub const fn is_en_passant(self) -> bool {
        self.detail >> KIND_SHIFT == EN_PASSANT
    }

    /// The side the king castles towards, when the move is castling.
    #[must_use]
    pub const fn castling_side(self) -> Option<CastlingSide> {
        if !self.is_castling() {
            return None;
        }
        if matches!(self.destination.file(), File::G) {
            Some(CastlingSide::King)
        } else {
            Some(CastlingSide::Queen)
        }
    }

    /// Whether the move is castling.
    #[must_use]
    pub const fn is_castling(self) -> bool {
        self.detail >> KIND_SHIFT == CASTLING
    }
}

#[expect(
    clippy::missing_fields_in_debug,
    reason = "the detail byte is shown decoded, as the capture, the promotion and the kind"
)]
impl Debug for Move {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let mut fields = formatter.debug_struct("Move");
        fields
            .field("origin", &self.origin)
            .field("destination", &self.destination)
            .field("role", &self.role);
        if let Some(capture) = self.capture() {
            fields.field("capture", &capture);
        }
        if let Some(promotion) = self.promotion() {
            fields.field("promotion", &promotion);
        }
        if self.is_en_passant() {
            fields.field("en_passant", &true);
        }
        if let Some(side) = self.castling_side() {
            fields.field("castling", &side);
        }
        fields.finish()
    }
}

/// The most moves a list holds: an upper bound of the legal moves of every position [`Position::from_setup`](crate::Position::from_setup) accepts (`docs/decisions/0005-the-move-list-holds-321-moves.md`).
const CAPACITY: usize = 321;

/// The legal moves of a position, held on the stack.
///
/// It holds at most 321 moves, more than any position judith accepts can have, so it never allocates and never overflows. It reads as a slice of moves (`Deref<Target = [Move]>`): its length, its moves by index, an iterator, `contains`. The order of the moves is unspecified.
///
/// ```
/// use judith::{Position, Role};
///
/// let moves = Position::starting().legal_moves();
/// assert_eq!(moves.len(), 20);
/// let knight_moves = moves.iter().filter(|candidate| candidate.role() == Role::Knight).count();
/// assert_eq!(knight_moves, 4);
/// for candidate in &moves {
///     assert!(!candidate.is_capture());
/// }
/// ```
#[derive(Clone)]
pub struct MoveList {
    moves: [Move; CAPACITY],
    length: usize,
}

impl MoveList {
    /// The empty list.
    #[must_use]
    pub(crate) const fn new() -> MoveList {
        MoveList {
            moves: [Move::normal(Square::A1, Square::A1, Role::Pawn, None, None); CAPACITY],
            length: 0,
        }
    }

    /// Adds `chess_move` at the end.
    ///
    /// # Preconditions
    ///
    /// The list is not full: generation never adds more moves than [`CAPACITY`], the bound decision 0005 proves.
    pub(crate) fn push(&mut self, chess_move: Move) {
        debug_assert!(
            self.length < CAPACITY,
            "a position has more than {CAPACITY} legal moves"
        );
        if let Some(slot) = self.moves.get_mut(self.length) {
            *slot = chess_move;
            self.length += 1;
        }
    }
}

impl Deref for MoveList {
    type Target = [Move];

    fn deref(&self) -> &[Move] {
        self.moves.get(..self.length).unwrap_or_default()
    }
}

impl<'list> IntoIterator for &'list MoveList {
    type Item = &'list Move;
    type IntoIter = core::slice::Iter<'list, Move>;

    fn into_iter(self) -> core::slice::Iter<'list, Move> {
        self.iter()
    }
}

impl Debug for MoveList {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.debug_list().entries(self.iter()).finish()
    }
}

#[cfg(test)]
mod tests {
    use super::{Move, MoveList};
    use crate::{CastlingSide, Role, Square};

    #[test]
    fn a_move_is_four_bytes() {
        assert_eq!(size_of::<Move>(), 4);
    }

    #[test]
    fn a_normal_move_keeps_its_squares_role_capture_and_promotion() {
        let quiet = Move::normal(Square::G1, Square::F3, Role::Knight, None, None);
        assert_eq!(quiet.origin(), Square::G1);
        assert_eq!(quiet.destination(), Square::F3);
        assert_eq!(quiet.role(), Role::Knight);
        assert_eq!(quiet.capture(), None);
        assert_eq!(quiet.promotion(), None);
        assert!(!quiet.is_capture() && !quiet.is_promotion() && !quiet.is_en_passant() && !quiet.is_castling());
        assert_eq!(quiet.castling_side(), None);
        for captured in [Role::Pawn, Role::Knight, Role::Bishop, Role::Rook, Role::Queen] {
            for promotion in [
                None,
                Some(Role::Knight),
                Some(Role::Bishop),
                Some(Role::Rook),
                Some(Role::Queen),
            ] {
                let role = if promotion.is_some() { Role::Pawn } else { Role::Queen };
                let capture = Move::normal(Square::B7, Square::A8, role, Some(captured), promotion);
                assert_eq!(capture.role(), role);
                assert_eq!(capture.capture(), Some(captured));
                assert_eq!(capture.promotion(), promotion);
                assert!(capture.is_capture());
                assert_eq!(capture.is_promotion(), promotion.is_some());
                assert!(!capture.is_en_passant() && !capture.is_castling());
            }
        }
    }

    /// An en passant capture takes a pawn and lands on the square it passed over (FIDE Laws, Article 3.7.4.1).
    #[test]
    fn an_en_passant_capture_takes_a_pawn() {
        let capture = Move::en_passant(Square::E5, Square::D6);
        assert_eq!((capture.origin(), capture.destination()), (Square::E5, Square::D6));
        assert_eq!(capture.role(), Role::Pawn);
        assert_eq!(capture.capture(), Some(Role::Pawn));
        assert!(capture.is_capture() && capture.is_en_passant());
        assert!(!capture.is_castling() && !capture.is_promotion());
    }

    /// Castling is the king's move of two squares towards the rook (FIDE Laws, Article 3.8.2).
    #[test]
    fn castling_is_the_kings_move_of_two_squares() {
        let cases = [
            (Square::E1, Square::G1, CastlingSide::King),
            (Square::E1, Square::C1, CastlingSide::Queen),
            (Square::E8, Square::G8, CastlingSide::King),
            (Square::E8, Square::C8, CastlingSide::Queen),
        ];
        for (origin, destination, side) in cases {
            let castling = Move::castling(origin, destination);
            assert_eq!((castling.origin(), castling.destination()), (origin, destination));
            assert_eq!(castling.role(), Role::King);
            assert_eq!(castling.castling_side(), Some(side));
            assert!(castling.is_castling());
            assert!(!castling.is_capture() && !castling.is_en_passant() && !castling.is_promotion());
        }
    }

    #[test]
    fn moves_are_equal_when_all_their_parts_are() {
        let queen = Move::normal(Square::A7, Square::A8, Role::Pawn, None, Some(Role::Queen));
        let knight = Move::normal(Square::A7, Square::A8, Role::Pawn, None, Some(Role::Knight));
        assert_ne!(queen, knight);
        assert_eq!(
            queen,
            Move::normal(Square::A7, Square::A8, Role::Pawn, None, Some(Role::Queen))
        );
        assert_ne!(
            Move::en_passant(Square::E5, Square::D6),
            Move::normal(Square::E5, Square::D6, Role::Pawn, Some(Role::Pawn), None)
        );
    }

    #[test]
    fn debug_names_the_parts_of_a_move() {
        let promotion = Move::normal(Square::B7, Square::A8, Role::Pawn, Some(Role::Rook), Some(Role::Queen));
        assert_eq!(
            format!("{promotion:?}"),
            "Move { origin: b7, destination: a8, role: Pawn, capture: Rook, promotion: Queen }"
        );
        assert_eq!(
            format!("{:?}", Move::castling(Square::E8, Square::C8)),
            "Move { origin: e8, destination: c8, role: King, castling: Queen }"
        );
        assert_eq!(
            format!("{:?}", Move::en_passant(Square::E5, Square::D6)),
            "Move { origin: e5, destination: d6, role: Pawn, capture: Pawn, en_passant: true }"
        );
    }

    #[test]
    fn a_list_reads_back_its_moves_in_order() {
        let mut list = MoveList::new();
        assert!(list.is_empty());
        let first = Move::normal(Square::E2, Square::E4, Role::Pawn, None, None);
        let second = Move::castling(Square::E1, Square::G1);
        list.push(first);
        list.push(second);
        assert_eq!(list.len(), 2);
        assert_eq!(&*list, &[first, second]);
        assert!(list.contains(&second));
        assert_eq!((&list).into_iter().copied().collect::<Vec<_>>(), [first, second]);
        assert_eq!(format!("{list:?}"), format!("[{first:?}, {second:?}]"));
    }

    #[test]
    fn a_full_list_holds_321_moves() {
        let mut list = MoveList::new();
        for index in 0..321 {
            let origin = Square::ALL[index % 64];
            let destination = Square::ALL[index / 64];
            list.push(Move::normal(origin, destination, Role::Queen, None, None));
        }
        assert_eq!(list.len(), 321);
        assert_eq!(list[320].origin(), Square::ALL[320 % 64]);
        assert_eq!(list[320].destination(), Square::ALL[5]);
    }

    #[test]
    #[should_panic(expected = "more than 321 legal moves")]
    fn a_move_beyond_the_capacity_is_caught_in_debug_builds() {
        let mut list = MoveList::new();
        for _ in 0..=321 {
            list.push(Move::castling(Square::E1, Square::G1));
        }
    }
}
