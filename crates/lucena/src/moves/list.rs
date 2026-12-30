//! The list of a position's legal moves, and the iterator that builds them.
//!
//! A [`MoveList`] holds sets of destinations and not moves (`docs/decisions/0007-the-move-list-holds-destination-sets.md`): move generation fills it, counting it builds no move, and [`Moves`] builds each [`Move`] as it is walked.

use super::{Move, PROMOTIONS, role_bits};
use crate::{Bitboard, Board, Role, Square};
use core::fmt::{self, Debug, Formatter};
use core::iter::FusedIterator;

/// The most entries a list holds (`docs/decisions/0007-the-move-list-holds-destination-sets.md`): a side has at most 16 pieces (decision 0003). Each piece other than a pawn, and each pinned pawn, takes one entry. The unpinned pawns take at most 7 together: an advance of one square and a capture on each side, each split into a promoting entry and another, and an advance of two squares, which never promotes; and at most 4 for each pawn. Each en passant capture takes one, at most 2. With `free` unpinned pawns that is at most 16 − free + min(7, 4 × free) + 2, which is largest, 23, at two.
const CAPACITY: usize = 23;

/// What an entry's destinations are, as flags: plain moves (none), promotions (four moves a destination), an en passant capture, and moves of pawns whose origins are found from the destination by the entry's step. A king's entry holds its castlings too, as its moves of two files.
const PLAIN: u8 = 0;
const PROMOTING: u8 = 1;
const TAKING_EN_PASSANT: u8 = 2;
const STEPPING: u8 = 4;

/// One piece of the side to move and the squares it may go to, or pawns that all move by the same step: 16 bytes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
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
/// A list never allocates: it holds at most 23 entries, each a bitboard of destinations: one per piece that can move, one per en passant capture, and for the pawns not pinned, one per step they move by (an advance of one or two squares, a capture on each side) and per promoting or not (decision 0007). Its length is a sum of popcounts, so counting moves builds none of them; each [`Move`] is built when the list is iterated, by value. The order of the moves is unspecified. A list is `Clone` but not `Copy`: it is too large to be copied unasked.
///
/// ```
/// use lucena::{Position, Role};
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
#[derive(Clone)]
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

    /// The moves, built one by one; to visit them all, `for_each` is faster than a `for` loop.
    pub fn iter(&self) -> Moves<'_> {
        Moves {
            list: self,
            next_entry: 0,
            current: UNUSED,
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

    /// The move from `origin` to `destination` promoting to `promotion`, when the list holds it: found in the entries' destination sets, and only that move built.
    pub(crate) fn find(&self, origin_square: Square, destination: Square, promotion: Option<Role>) -> Option<Move> {
        let entry = self
            .entries()
            .iter()
            .find(|entry| entry.destinations.contains(destination) && origin(entry, destination) == origin_square)?;
        match (entry.kind & PROMOTING != 0, promotion) {
            (false, None) => Some(self.build(entry, destination, Role::Queen)),
            (true, Some(role)) if PROMOTIONS.contains(&role) => Some(self.build(entry, destination, role)),
            _ => None,
        }
    }

    /// The move of `entry` to `destination`, promoting to `promotion` when the entry promotes, its captured role read from the board.
    fn build(&self, entry: &Entry, destination: Square, promotion: Role) -> Move {
        build(
            entry,
            destination,
            role_bits(self.board.role_at(destination)),
            promotion,
        )
    }
}

/// The role standing on each square of a board, as three sets: a square is in the set of each bit its role has in [`role_bits`], and in none when it is empty.
///
/// Reading a role takes no branch, where [`Board::role_at`] tests the role sets one after the other: which role stands on the next destination of a walk cannot be foreseen. The sets cost their unions first, so they serve a walk to its end; one move alone reads its captured role from the board.
#[derive(Clone, Copy)]
struct RoleSets([Bitboard; 3]);

impl RoleSets {
    /// The roles standing on `board`.
    fn of(board: &Board) -> RoleSets {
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

    /// The bits, as [`role_bits`] gives them, of the role standing on `square`.
    const fn bits_at(self, square: Square) -> u8 {
        let [low, middle, high] = self.0;
        low.contains(square) as u8 | ((middle.contains(square) as u8) << 1) | ((high.contains(square) as u8) << 2)
    }
}

/// The move of `entry` to `destination`, capturing the role `captured` gives the bits of, promoting to `promotion` when the entry promotes.
fn build(entry: &Entry, destination: Square, captured: u8, promotion: Role) -> Move {
    match entry.kind {
        PLAIN if entry.role == Role::King && entry.origin.file().index().abs_diff(destination.file().index()) == 2 => {
            Move::castling(entry.origin, destination)
        }
        PLAIN => Move::capturing_bits(entry.origin, destination, entry.role, captured, None),
        STEPPING => Move::capturing_bits(origin(entry, destination), destination, Role::Pawn, captured, None),
        TAKING_EN_PASSANT => Move::en_passant(entry.origin, destination),
        _ => Move::capturing_bits(
            origin(entry, destination),
            destination,
            Role::Pawn,
            captured,
            Some(promotion),
        ),
    }
}

/// `each` applied to the moves of `entry` in the order of [`Moves::next`], the entry's kind looked at once.
#[inline]
fn fold_entry<Accumulated>(
    roles: RoleSets,
    entry: Entry,
    mut accumulated: Accumulated,
    each: &mut impl FnMut(Accumulated, Move) -> Accumulated,
) -> Accumulated {
    match entry.kind {
        STEPPING => {
            for destination in entry.destinations {
                let captured = roles.bits_at(destination);
                let chess_move =
                    Move::capturing_bits(origin(&entry, destination), destination, Role::Pawn, captured, None);
                accumulated = each(accumulated, chess_move);
            }
        }
        PLAIN if entry.role != Role::King => {
            for destination in entry.destinations {
                let captured = roles.bits_at(destination);
                let chess_move = Move::capturing_bits(entry.origin, destination, entry.role, captured, None);
                accumulated = each(accumulated, chess_move);
            }
        }
        // The king's moves, whose castlings are told apart one by one, and an en passant capture.
        PLAIN | TAKING_EN_PASSANT => {
            for destination in entry.destinations {
                let captured = roles.bits_at(destination);
                accumulated = each(accumulated, build(&entry, destination, captured, Role::Queen));
            }
        }
        _ => {
            for destination in entry.destinations {
                let captured = roles.bits_at(destination);
                for promotion in PROMOTIONS {
                    accumulated = each(accumulated, build(&entry, destination, captured, promotion));
                }
            }
        }
    }
    accumulated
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
#[must_use = "iterators are lazy and do nothing unless consumed"]
pub struct Moves<'list> {
    list: &'list MoveList,
    // The index of the entry after the current one.
    next_entry: usize,
    // The current entry, its destinations those not yet visited; and the promotions already given for the first of them.
    current: Entry,
    promotion: usize,
}

impl Iterator for Moves<'_> {
    type Item = Move;

    fn next(&mut self) -> Option<Move> {
        while self.current.destinations.is_empty() {
            self.current = *self.list.entries().get(self.next_entry)?;
            self.next_entry += 1;
        }
        let destination = self.current.destinations.first()?;
        let promotion = PROMOTIONS.get(self.promotion).copied().unwrap_or(Role::Queen);
        if self.current.kind & PROMOTING != 0 && self.promotion + 1 < PROMOTIONS.len() {
            self.promotion += 1;
        } else {
            self.promotion = 0;
            self.current.destinations.remove(destination);
        }
        Some(self.list.build(&self.current, destination, promotion))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let current = move_count(&self.current).saturating_sub(self.promotion);
        let after: usize = self
            .list
            .entries()
            .get(self.next_entry..)
            .map_or(0, |rest| rest.iter().map(move_count).sum());
        (current + after, Some(current + after))
    }

    /// The moves `next` would give, the kind of each entry looked at once and not at every move: `for_each`, `sum`, `count` and `last` go through here; a `for` loop, and collecting into a `Vec`, do not.
    fn fold<Accumulated, Each>(self, initial: Accumulated, mut each: Each) -> Accumulated
    where
        Each: FnMut(Accumulated, Move) -> Accumulated,
    {
        let Moves {
            list,
            next_entry,
            mut current,
            promotion,
        } = self;
        let roles = RoleSets::of(&list.board);
        let mut accumulated = initial;
        // The promotions left to the square `next` stopped at.
        if promotion > 0
            && let Some(destination) = current.destinations.first()
        {
            let captured = roles.bits_at(destination);
            for role in PROMOTIONS.into_iter().skip(promotion) {
                accumulated = each(accumulated, build(&current, destination, captured, role));
            }
            current.destinations.remove(destination);
        }
        // One call for every entry, the one `next` stopped at included, so that the compiler inlines it.
        let mut following = list.entries().iter().skip(next_entry);
        loop {
            accumulated = fold_entry(roles, current, accumulated, &mut each);
            match following.next() {
                Some(entry) => current = *entry,
                None => return accumulated,
            }
        }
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
    use super::{MoveList, RoleSets};
    use crate::moves::{Move, PROMOTIONS, role_from_bits};
    use crate::random::{Xorshift, random_setup};
    use crate::{Bitboard, Piece, Role, Square};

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
                met[expected.map_or(6, Role::index)] += 1;
            }
        }
        assert!(
            met.iter().all(|count| *count > 0),
            "every role and an empty square: {met:?}"
        );
    }

    #[test]
    #[cfg(target_pointer_width = "64")]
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
    #[cfg(debug_assertions)]
    #[should_panic(expected = "more than 23 entries")]
    fn an_entry_beyond_the_capacity_is_caught_in_debug_builds() {
        let mut list = list_on("4k3/8/8/8/8/8/8/4K3 w - - 0 1");
        for index in 0..=23 {
            list.push_moves(Square::ALL[index], Role::Queen, Bitboard::EMPTY.with(Square::H8));
        }
    }
}
