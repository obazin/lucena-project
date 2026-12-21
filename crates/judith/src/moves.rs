//! Moves: what a move does, as a position's legal moves give it.
//!
//! A [`Move`] says which piece goes from where to where, what it captures, what it promotes to, and whether it castles or takes en passant. Moves are made by a position's move generation only, so a move is always one that some position allows; whether it is legal in another position is what [`Position::is_legal`](crate::Position::is_legal) answers.

use crate::{Bitboard, Board, CastlingSide, File, Piece, Role, Square};
use core::fmt::{self, Debug, Formatter};
use core::iter::FusedIterator;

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

/// The most entries a list holds (`docs/decisions/0007-the-move-list-holds-destination-sets.md`): a side has at most 16 pieces (decision 0003). Each piece other than a pawn, and each pinned pawn, takes one entry. The unpinned pawns take at most 7 together: an advance of one square and a capture on each side, each split into a promoting entry and another, and an advance of two squares, which never promotes; and at most 4 for each pawn. Each en passant capture takes one, at most 2. With `free` unpinned pawns that is at most 16 − free + min(7, 4 × free) + 2, which is largest, 23, at two.
const CAPACITY: usize = 23;

/// The roles a pawn promotes to (FIDE Laws, Article 3.7.5.1), the queen first.
pub(crate) const PROMOTIONS: [Role; 4] = [Role::Queen, Role::Rook, Role::Bishop, Role::Knight];

/// What an entry's destinations are, as flags: plain moves (none), promotions (four moves a destination), an en passant capture, and moves of pawns whose origins are found from the destination by the entry's step. A king's entry holds its castlings too, as its moves of two files.
const PLAIN: u8 = 0;
const PROMOTING: u8 = 1;
const TAKING_EN_PASSANT: u8 = 2;
const STEPPING: u8 = 4;

/// One piece of the side to move and the squares it may go to, or pawns that all move by the same step: 16 bytes.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Entry {
    destinations: Bitboard,
    origin: Square,
    role: Role,
    kind: u8,
    // For a stepping entry, the destination's index minus the origin's, modulo 256.
    step: u8,
}

/// The value of the entries not in use: all zero bytes, so that a new list is cheap to make.
const UNUSED: Entry = Entry {
    destinations: Bitboard::EMPTY,
    origin: Square::A1,
    role: Role::Pawn,
    kind: PLAIN,
    step: 0,
};

/// The legal moves of a position, held on the stack as each piece's set of destinations.
///
/// A list never allocates: it holds at most 23 entries, each a bitboard of destinations: one per piece that can move, one per en passant capture, and for the pawns not pinned, one per step they move by (an advance of one or two squares, a capture on each side) and per promoting or not (decision 0007). Its length is a sum of popcounts, so counting moves builds none of them; each [`Move`] is built when the list is iterated, by value. The order of the moves is unspecified.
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
/// assert!(moves.get(20).is_none());
/// ```
#[derive(Clone, Copy)]
pub struct MoveList {
    entries: [Entry; CAPACITY],
    count: u8,
    // The board the moves are played on, for the role each capture takes.
    board: Board,
}

impl MoveList {
    /// The empty list of the moves played on `board`.
    #[must_use]
    pub(crate) const fn new(board: Board) -> MoveList {
        MoveList {
            entries: [UNUSED; CAPACITY],
            count: 0,
            board,
        }
    }

    /// Adds an entry, unless it has no destination.
    ///
    /// # Preconditions
    ///
    /// The list is not full: generation adds one entry per piece and per en passant capture, at most [`CAPACITY`].
    fn push(&mut self, origin: Square, role: Role, destinations: Bitboard, kind: u8, step: u8) {
        if destinations.is_empty() {
            return;
        }
        debug_assert!(usize::from(self.count) < CAPACITY, "more than {CAPACITY} entries");
        if let Some(slot) = self.entries.get_mut(usize::from(self.count)) {
            *slot = Entry {
                destinations,
                origin,
                role,
                kind,
                step,
            };
            self.count += 1;
        }
    }

    /// Adds the moves of the piece of `role` on `origin` to `destinations`; for the king, a move of two files is castling.
    pub(crate) fn push_moves(&mut self, origin: Square, role: Role, destinations: Bitboard) {
        self.push(origin, role, destinations, PLAIN, 0);
    }

    /// Adds the pawn's moves from `origin` to `destinations` on the last rank, each as its four promotions.
    pub(crate) fn push_promotions(&mut self, origin: Square, destinations: Bitboard) {
        self.push(origin, Role::Pawn, destinations, PROMOTING, 0);
    }

    /// Adds the moves of pawns to `destinations`, each from the square `step` indexes before it (8 for White's advance of one square, −8 for Black's).
    pub(crate) fn push_pawn_moves(&mut self, destinations: Bitboard, step: i8) {
        self.push(Square::A1, Role::Pawn, destinations, STEPPING, step.cast_unsigned());
    }

    /// Adds the moves of pawns to `destinations` on the last rank, each from the square `step` indexes before it, and each as its four promotions.
    pub(crate) fn push_pawn_promotions(&mut self, destinations: Bitboard, step: i8) {
        self.push(
            Square::A1,
            Role::Pawn,
            destinations,
            STEPPING | PROMOTING,
            step.cast_unsigned(),
        );
    }

    /// Adds the en passant capture of the pawn on `origin` to `destination`.
    pub(crate) fn push_en_passant(&mut self, origin: Square, destination: Square) {
        self.push(
            origin,
            Role::Pawn,
            Bitboard::EMPTY.with(destination),
            TAKING_EN_PASSANT,
            0,
        );
    }

    /// The entries in use.
    fn entries(&self) -> &[Entry] {
        self.entries.get(..usize::from(self.count)).unwrap_or_default()
    }

    /// The number of moves, counted without building them.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries().iter().map(move_count).sum()
    }

    /// Whether there is no move: the side to move is checkmated or stalemated.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// The moves, built one by one.
    #[must_use]
    pub fn iter(&self) -> Moves<'_> {
        Moves {
            list: self,
            entry: 0,
            remaining: self
                .entries()
                .first()
                .map_or(Bitboard::EMPTY, |entry| entry.destinations),
            promotion: 0,
        }
    }

    /// The move at `index` in the order of [`MoveList::iter`], or `None` past the end.
    ///
    /// It builds the moves before it, so its cost grows with `index`: to visit every move, iterate the list.
    #[must_use]
    pub fn get(&self, index: usize) -> Option<Move> {
        self.iter().nth(index)
    }

    /// Whether `chess_move` is in the list: equal to one of its moves in every part, its captured role and its kind included.
    #[must_use]
    pub fn contains(&self, chess_move: Move) -> bool {
        self.entries().iter().any(|entry| {
            entry.destinations.contains(chess_move.destination())
                && origin(entry, chess_move.destination()) == chess_move.origin()
                && (entry.kind & PROMOTING == 0
                    || chess_move.promotion().is_some_and(|role| PROMOTIONS.contains(&role)))
                && self.build(
                    entry,
                    chess_move.destination(),
                    chess_move.promotion().unwrap_or(Role::Queen),
                ) == chess_move
        })
    }

    /// The move of `entry` to `destination`, promoting to `promotion` when the entry promotes.
    fn build(&self, entry: &Entry, destination: Square, promotion: Role) -> Move {
        if entry.kind & STEPPING != 0 {
            let promotion = if entry.kind & PROMOTING == 0 {
                None
            } else {
                Some(promotion)
            };
            return Move::normal(
                origin(entry, destination),
                destination,
                Role::Pawn,
                self.captured(destination),
                promotion,
            );
        }
        match entry.kind {
            TAKING_EN_PASSANT => Move::en_passant(entry.origin, destination),
            PROMOTING => Move::normal(
                entry.origin,
                destination,
                Role::Pawn,
                self.captured(destination),
                Some(promotion),
            ),
            _ if entry.role == Role::King && entry.origin.file().index().abs_diff(destination.file().index()) == 2 => {
                Move::castling(entry.origin, destination)
            }
            _ => Move::normal(entry.origin, destination, entry.role, self.captured(destination), None),
        }
    }

    /// The role of the piece on `destination`, which a move there takes.
    fn captured(&self, destination: Square) -> Option<Role> {
        if self.board.occupied().contains(destination) {
            self.board.piece_at(destination).map(Piece::role)
        } else {
            None
        }
    }
}

/// The square the move of `entry` to `destination` starts from.
const fn origin(entry: &Entry, destination: Square) -> Square {
    if entry.kind & STEPPING == 0 {
        entry.origin
    } else {
        Square::from_index_modulo(destination.index().wrapping_sub(entry.step))
    }
}

/// The number of moves of `entry`: one a destination, four for a promoting entry.
const fn move_count(entry: &Entry) -> usize {
    let count = entry.destinations.count() as usize;
    if entry.kind & PROMOTING == 0 {
        count
    } else {
        count * PROMOTIONS.len()
    }
}

/// The moves of a [`MoveList`], built one by one as it is iterated.
#[derive(Clone, Debug)]
pub struct Moves<'list> {
    list: &'list MoveList,
    entry: usize,
    // The destinations of the current entry not yet visited, and the promotions already given for the first of them.
    remaining: Bitboard,
    promotion: usize,
}

impl Iterator for Moves<'_> {
    type Item = Move;

    fn next(&mut self) -> Option<Move> {
        loop {
            let entry = self.list.entries().get(self.entry)?;
            if let Some(destination) = self.remaining.first() {
                let promotion = PROMOTIONS.get(self.promotion).copied().unwrap_or(Role::Queen);
                if entry.kind & PROMOTING != 0 && self.promotion + 1 < PROMOTIONS.len() {
                    self.promotion += 1;
                } else {
                    self.promotion = 0;
                    self.remaining.remove(destination);
                }
                return Some(self.list.build(entry, destination, promotion));
            }
            self.entry += 1;
            self.remaining = self
                .list
                .entries()
                .get(self.entry)
                .map_or(Bitboard::EMPTY, |next| next.destinations);
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let entries = self.list.entries();
        let current = entries.get(self.entry).map_or(0, |entry| {
            let count = self.remaining.count() as usize;
            if entry.kind & PROMOTING == 0 {
                count
            } else {
                (count * PROMOTIONS.len()).saturating_sub(self.promotion)
            }
        });
        let after: usize = entries
            .get(self.entry + 1..)
            .map_or(0, |rest| rest.iter().map(move_count).sum());
        (current + after, Some(current + after))
    }
}

impl ExactSizeIterator for Moves<'_> {}

impl FusedIterator for Moves<'_> {}

impl<'list> IntoIterator for &'list MoveList {
    type Item = Move;
    type IntoIter = Moves<'list>;

    fn into_iter(self) -> Moves<'list> {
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
    use super::{Move, MoveList, PROMOTIONS};
    use crate::{Bitboard, CastlingSide, Role, Square};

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
    fn a_list_is_small_and_copyable() {
        assert_eq!(size_of::<MoveList>(), 440);
    }

    fn list_on(fen: &str) -> MoveList {
        MoveList::new(crate::Setup::from_fen(fen).unwrap().board())
    }

    #[test]
    fn a_list_builds_its_moves_from_its_entries() {
        let mut list = list_on("r3k3/1P6/8/8/8/8/8/4K2R w K - 0 1");
        assert!(list.is_empty());
        assert_eq!(list.len(), 0);
        list.push_moves(Square::H1, Role::Rook, Bitboard::EMPTY);
        assert!(list.is_empty(), "an entry with no destination is not kept");
        list.push_moves(Square::E1, Role::King, [Square::F1, Square::G1].into_iter().collect());
        list.push_promotions(Square::B7, [Square::A8, Square::B8].into_iter().collect());
        assert_eq!(list.len(), 10);
        let moves: Vec<Move> = list.iter().collect();
        assert_eq!(moves.len(), 10);
        assert_eq!(list.iter().len(), 10);
        assert_eq!(moves[0], Move::normal(Square::E1, Square::F1, Role::King, None, None));
        assert_eq!(moves[1], Move::castling(Square::E1, Square::G1));
        let promotions: Vec<Move> = PROMOTIONS
            .iter()
            .map(|role| Move::normal(Square::B7, Square::A8, Role::Pawn, Some(Role::Rook), Some(*role)))
            .chain(
                PROMOTIONS
                    .iter()
                    .map(|role| Move::normal(Square::B7, Square::B8, Role::Pawn, None, Some(*role))),
            )
            .collect();
        assert_eq!(moves[2..], promotions);
        for (index, chess_move) in moves.iter().enumerate() {
            assert_eq!(list.get(index), Some(*chess_move));
            assert!(list.contains(*chess_move));
        }
        assert_eq!(list.get(10), None);
        let mut moves_left = list.iter();
        for left in (0..10).rev() {
            moves_left.next();
            assert_eq!(moves_left.len(), left);
        }
        assert_eq!(moves_left.next(), None);
        assert_eq!(moves_left.next(), None);
        assert!(
            !list.contains(Move::normal(
                Square::B7,
                Square::A8,
                Role::Pawn,
                None,
                Some(Role::Queen)
            )),
            "the capture is part of the move"
        );
        assert!(
            !list.contains(Move::normal(Square::B7, Square::B8, Role::Pawn, None, None)),
            "a pawn on b8 must promote"
        );
        assert!(
            !list.contains(Move::normal(Square::E1, Square::G1, Role::King, None, None)),
            "e1 to g1 is castling"
        );
        assert_eq!(format!("{list:?}"), format!("{moves:?}"));
    }

    #[test]
    fn an_en_passant_entry_holds_one_capture() {
        let mut list = list_on("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1");
        list.push_en_passant(Square::E5, Square::D6);
        assert_eq!(
            list.iter().collect::<Vec<_>>(),
            [Move::en_passant(Square::E5, Square::D6)]
        );
        assert!(!list.contains(Move::normal(Square::E5, Square::D6, Role::Pawn, None, None)));
    }

    #[test]
    fn a_pawn_set_entry_finds_each_origin_from_its_step() {
        let mut list = list_on("4k3/1P6/8/8/8/2p5/3P4/4K3 w - - 0 1");
        list.push_pawn_moves(Bitboard::EMPTY.with(Square::D3), 8);
        list.push_pawn_moves(Bitboard::EMPTY.with(Square::D4), 16);
        list.push_pawn_moves(Bitboard::EMPTY.with(Square::C3), 7);
        list.push_pawn_promotions(Bitboard::EMPTY.with(Square::B8), 8);
        assert_eq!(list.len(), 7);
        let mut moves = vec![
            Move::normal(Square::D2, Square::D3, Role::Pawn, None, None),
            Move::normal(Square::D2, Square::D4, Role::Pawn, None, None),
            Move::normal(Square::D2, Square::C3, Role::Pawn, Some(Role::Pawn), None),
        ];
        moves.extend(
            PROMOTIONS
                .iter()
                .map(|role| Move::normal(Square::B7, Square::B8, Role::Pawn, None, Some(*role))),
        );
        assert_eq!(list.iter().collect::<Vec<_>>(), moves);
        for chess_move in &moves {
            assert!(list.contains(*chess_move));
        }
        assert!(
            !list.contains(Move::normal(Square::C2, Square::C3, Role::Pawn, Some(Role::Pawn), None)),
            "the step gives the origin"
        );
    }

    #[test]
    fn a_black_pawn_set_entry_steps_down_the_board() {
        let mut list = list_on("4k3/3p4/4P3/8/8/8/8/4K3 b - - 0 1");
        list.push_pawn_moves(Bitboard::EMPTY.with(Square::D6), -8);
        list.push_pawn_moves(Bitboard::EMPTY.with(Square::D5), -16);
        list.push_pawn_moves(Bitboard::EMPTY.with(Square::E6), -7);
        assert_eq!(
            list.iter().collect::<Vec<_>>(),
            [
                Move::normal(Square::D7, Square::D6, Role::Pawn, None, None),
                Move::normal(Square::D7, Square::D5, Role::Pawn, None, None),
                Move::normal(Square::D7, Square::E6, Role::Pawn, Some(Role::Pawn), None),
            ]
        );
    }

    #[test]
    fn a_full_list_holds_23_entries() {
        let mut list = list_on("4k3/8/8/8/8/8/8/4K3 w - - 0 1");
        for index in 0..23 {
            list.push_moves(Square::ALL[index], Role::Queen, Bitboard::EMPTY.with(Square::H8));
        }
        assert_eq!(list.len(), 23);
        assert_eq!(list.get(22).map(Move::origin), Some(Square::ALL[22]));
    }

    #[test]
    #[should_panic(expected = "more than 23 entries")]
    fn an_entry_beyond_the_capacity_is_caught_in_debug_builds() {
        let mut list = list_on("4k3/8/8/8/8/8/8/4K3 w - - 0 1");
        for index in 0..=23 {
            list.push_moves(Square::ALL[index], Role::Queen, Bitboard::EMPTY.with(Square::H8));
        }
    }
}
