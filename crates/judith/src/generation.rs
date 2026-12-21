//! Legal move generation: the moves of a position that leave the mover's king safe.
//!
//! Legality is settled while generating, never by playing a move and testing it (`docs/design.md`). Two masks do it, from what the position caches: under a single check, a piece other than the king may only capture the checker or step between it and the king; a pinned piece may only move along the line through its king and its pinner. Under a double check only the king moves. The king's own destinations are tested with the king taken off the board, so it cannot step away along the line of a slider that checks it.

use crate::attacks::{
    attackers, attackers_through, between, bishop_attacks, king_attacks, knight_attacks, line, pawn_attacks,
    queen_attacks, rook_attacks,
};
use crate::{Bitboard, Board, CastlingSide, Color, File, Move, MoveList, Piece, Position, Rank, Role, Square};

impl Position {
    /// The legal moves of the side to move (FIDE Laws, Articles 3.1 to 3.9), in an unspecified order.
    ///
    /// ```
    /// use judith::Position;
    ///
    /// let moves = Position::starting().legal_moves();
    /// assert_eq!(moves.len(), 20);
    /// assert!(moves.iter().all(|candidate| candidate.origin().rank() <= judith::Rank::Second));
    /// ```
    #[must_use]
    pub fn legal_moves(&self) -> MoveList {
        let mut moves = MoveList::new(self.board());
        generate(self, &mut moves);
        moves
    }

    /// The en passant square, when a pawn of the side to move can take there legally (FIDE Laws, Articles 3.7.4.1 and 3.9); otherwise `None`.
    ///
    /// [`Position::en_passant_square`] gives the square after every advance of two squares, as FEN writes it (decision 0002); this one only when the capture is a legal move, which is when the position differs from the same one without it (FIDE Laws, Article 9.2.3).
    ///
    /// ```
    /// use judith::{Position, Square};
    ///
    /// let no_capturer = Position::from_fen("4k3/8/8/3p4/8/8/8/4K3 w - d6 0 2")?;
    /// assert_eq!(no_capturer.en_passant_square(), Some(Square::D6));
    /// assert_eq!(no_capturer.legal_en_passant_square(), None);
    ///
    /// let capturer = Position::from_fen("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 2")?;
    /// assert_eq!(capturer.legal_en_passant_square(), Some(Square::D6));
    /// # Ok::<(), judith::FenError>(())
    /// ```
    #[must_use]
    pub fn legal_en_passant_square(&self) -> Option<Square> {
        let board = self.board();
        let mover = self.side_to_move();
        let king = board.by_piece(Piece::new(mover, Role::King)).first()?;
        let origins = legal_en_passant_origins(self, &board, king, mover);
        self.en_passant_square().filter(|_| !origins.is_empty())
    }

    /// Whether `chess_move` is one of the legal moves of this position: equal to one of them in every part, its captured role and its kind included, so a move of another position with the same squares but a different capture is not legal here.
    #[must_use]
    pub fn is_legal(&self, chess_move: Move) -> bool {
        self.legal_moves().contains(chess_move)
    }
}

/// Adds the legal moves of `position` to `moves`.
fn generate(position: &Position, list: &mut MoveList) {
    let board = position.board_reference();
    let mover = position.side_to_move();
    // A position always has a king of each side: validation checks it.
    let Some(king) = board.by_piece(Piece::new(mover, Role::King)).first() else {
        return;
    };
    let checkers = position.checkers();
    let mut king_reach = king_destinations(board, king, mover);
    if checkers.is_empty() {
        king_reach |= castling_destinations(position, board, king, mover);
    }
    list.push_moves(king, Role::King, king_reach);
    if checkers.count() > 1 {
        return;
    }
    let targets = match checkers.first() {
        Some(checker) => between(king, checker).with(checker),
        None => Bitboard::FULL,
    } & !board.by_color(mover);
    let pinned = position.pinned();
    let occupied = board.occupied();
    // A pinned piece moves along the line through its king; a pinned knight, never.
    let allowed = |origin: Square| {
        if pinned.contains(origin) {
            line(king, origin) & targets
        } else {
            targets
        }
    };
    let ours = board.by_color(mover);
    for origin in board.by_role(Role::Knight) & ours & !pinned {
        list.push_moves(origin, Role::Knight, knight_attacks(origin) & targets);
    }
    for origin in board.by_role(Role::Bishop) & ours {
        list.push_moves(origin, Role::Bishop, bishop_attacks(origin, occupied) & allowed(origin));
    }
    for origin in board.by_role(Role::Rook) & ours {
        list.push_moves(origin, Role::Rook, rook_attacks(origin, occupied) & allowed(origin));
    }
    for origin in board.by_role(Role::Queen) & ours {
        list.push_moves(origin, Role::Queen, queen_attacks(origin, occupied) & allowed(origin));
    }
    pawn_moves(board, king, mover, targets, pinned, list);
    en_passant_moves(position, board, king, mover, list);
}

/// The en passant captures onto the position's en passant square (FIDE Laws, Article 3.7.4.1) that leave the mover's king safe.
fn en_passant_moves(position: &Position, board: &Board, king: Square, mover: Color, list: &mut MoveList) {
    let Some(destination) = position.en_passant_square() else {
        return;
    };
    for origin in legal_en_passant_origins(position, board, king, mover) {
        list.push_en_passant(origin, destination);
    }
}

/// The squares of the mover's pawns that can take en passant without leaving their king in check (FIDE Laws, Articles 3.7.4.1 and 3.9).
///
/// En passant is the one move that removes a piece from a square other than its destination: it can uncover the king along the rank of both pawns, or answer a check by taking the pawn that gives it. So each capture is judged on the board after it, with no mask; this judgement holds under a double check too, which no capture answers.
fn legal_en_passant_origins(position: &Position, board: &Board, king: Square, mover: Color) -> Bitboard {
    let Some(destination) = position.en_passant_square() else {
        return Bitboard::EMPTY;
    };
    let mut origins = Bitboard::EMPTY;
    for origin in pawn_attacks(!mover, destination) & board.by_piece(Piece::new(mover, Role::Pawn)) {
        let mut after = *board;
        after.remove_piece(origin);
        after.remove_piece(Square::new(destination.file(), origin.rank()));
        after.set_piece(destination, Piece::new(mover, Role::Pawn));
        if attackers(&after, king, !mover).is_empty() {
            origins.insert(origin);
        }
    }
    origins
}

/// The king's steps to squares no opposing piece attacks, the king taken off the board first.
fn king_destinations(board: &Board, king: Square, mover: Color) -> Bitboard {
    let without_king = board.occupied().without(king);
    let mut reach = Bitboard::EMPTY;
    for destination in king_attacks(king) & !board.by_color(mover) {
        if attackers_through(board, destination, !mover, without_king).is_empty() {
            reach.insert(destination);
        }
    }
    reach
}

/// The king's destinations when castling on each side the mover still has the right to, its king not in check (FIDE Laws, Article 3.8.2): the squares between king and rook empty, and neither the square the king crosses nor the one it reaches attacked.
///
/// A right held means its king and rook stand on their starting squares: validation checks it.
fn castling_destinations(position: &Position, board: &Board, king: Square, mover: Color) -> Bitboard {
    let mut reach = Bitboard::EMPTY;
    let rank = king.rank();
    let occupied = board.occupied();
    for (side, rook_file, crossed_file, destination_file) in [
        (CastlingSide::King, File::H, File::F, File::G),
        (CastlingSide::Queen, File::A, File::D, File::C),
    ] {
        if !position.castling_rights().has(mover, side) {
            continue;
        }
        let rook = Square::new(rook_file, rank);
        let crossed = Square::new(crossed_file, rank);
        let destination = Square::new(destination_file, rank);
        let safe = |square: Square| attackers(board, square, !mover).is_empty();
        if (between(king, rook) & occupied).is_empty() && safe(crossed) && safe(destination) {
            reach.insert(destination);
        }
    }
    reach
}

/// The pawns' advances of one and two squares and their captures, promoting when they reach the last rank.
///
/// The pawns not pinned move together, as sets shifted by one step: an advance of one square, of two, a capture towards the a-file and one towards the h-file. A pinned pawn moves alone, along its pin line.
fn pawn_moves(board: &Board, king: Square, mover: Color, targets: Bitboard, pinned: Bitboard, list: &mut MoveList) {
    let pawns = board.by_piece(Piece::new(mover, Role::Pawn));
    let empty = !board.occupied();
    let opponents = board.by_color(!mover);
    for origin in pawns & pinned {
        pinned_pawn_moves(board, king, mover, origin, targets, list);
    }
    let free = (pawns & !pinned).bits();
    let can_take_towards_a = free & !Bitboard::from_file(File::A).bits();
    let can_take_towards_h = free & !Bitboard::from_file(File::H).bits();
    let (advance, advance_twice, towards_a, towards_h, last_rank) = if mover == Color::White {
        let advance = (free << 8) & empty.bits();
        (
            advance,
            ((advance & Bitboard::from_rank(Rank::Third).bits()) << 8) & empty.bits(),
            (can_take_towards_a << 7) & opponents.bits(),
            (can_take_towards_h << 9) & opponents.bits(),
            Bitboard::from_rank(Rank::Eighth),
        )
    } else {
        let advance = (free >> 8) & empty.bits();
        (
            advance,
            ((advance & Bitboard::from_rank(Rank::Sixth).bits()) >> 8) & empty.bits(),
            (can_take_towards_a >> 9) & opponents.bits(),
            (can_take_towards_h >> 7) & opponents.bits(),
            Bitboard::from_rank(Rank::First),
        )
    };
    let forward: i8 = if mover == Color::White { 8 } else { -8 };
    for (destinations, step) in [
        (advance, forward),
        (advance_twice, 2 * forward),
        (towards_a, forward - 1),
        (towards_h, forward + 1),
    ] {
        let destinations = Bitboard::from_bits(destinations) & targets;
        list.push_pawn_moves(destinations & !last_rank, step);
        list.push_pawn_promotions(destinations & last_rank, step);
    }
}

/// The moves of the pinned pawn on `origin`, along the line through its king.
fn pinned_pawn_moves(
    board: &Board,
    king: Square,
    mover: Color,
    origin: Square,
    targets: Bitboard,
    list: &mut MoveList,
) {
    let (forward, starting_rank, last_but_one) = if mover == Color::White {
        (1, Rank::Second, Rank::Seventh)
    } else {
        (-1, Rank::Seventh, Rank::Second)
    };
    let occupied = board.occupied();
    let mut reach = pawn_attacks(mover, origin) & board.by_color(!mover);
    if let Some(one) = origin.offset(0, forward)
        && !occupied.contains(one)
    {
        reach.insert(one);
        if origin.rank() == starting_rank
            && let Some(two) = one.offset(0, forward)
            && !occupied.contains(two)
        {
            reach.insert(two);
        }
    }
    reach &= line(king, origin) & targets;
    if origin.rank() == last_but_one {
        list.push_promotions(origin, reach);
    } else {
        list.push_moves(origin, Role::Pawn, reach);
    }
}

#[cfg(test)]
mod tests {
    use crate::random::{Xorshift, random_setup};
    use crate::{CastlingRights, CastlingSide, Color, File, Move, Piece, Position, Rank, Role, Setup, Square, naive};

    fn position(fen: &str) -> Position {
        Position::from_fen(fen).expect(fen)
    }

    /// The moves of `fen`, as (origin, destination, promotion), sorted.
    fn moves(fen: &str) -> Vec<(Square, Square, Option<Role>)> {
        let mut found: Vec<_> = position(fen)
            .legal_moves()
            .iter()
            .map(|found| (found.origin(), found.destination(), found.promotion()))
            .collect();
        found.sort();
        found
    }

    /// The destinations of the piece on `origin` in `fen`, sorted.
    fn destinations(fen: &str, origin: Square) -> Vec<Square> {
        let mut found: Vec<_> = moves(fen)
            .into_iter()
            .filter(|(from, _, _)| *from == origin)
            .map(|(_, to, _)| to)
            .collect();
        found.dedup();
        found
    }

    /// A piece pinned to its king moves only along the line of the pin, capturing the pinner included (FIDE Laws, Articles 3.9 and 3.10).
    #[test]
    fn a_pinned_piece_keeps_to_the_line_of_its_pin() {
        let rook = "4r1k1/8/8/8/8/8/4R3/4K3 w - - 0 1";
        assert_eq!(
            destinations(rook, Square::E2),
            [Square::E3, Square::E4, Square::E5, Square::E6, Square::E7, Square::E8]
        );
        let bishop = "4k3/8/8/b7/8/8/3B4/4K3 w - - 0 1";
        assert_eq!(destinations(bishop, Square::D2), [Square::C3, Square::B4, Square::A5]);
        assert!(
            destinations("4k3/8/8/8/8/8/8/rN2K3 w - - 0 1", Square::B1).is_empty(),
            "a pinned knight"
        );
        assert_eq!(
            destinations("4r1k1/8/8/8/8/8/4P3/4K3 w - - 0 1", Square::E2),
            [Square::E3, Square::E4],
            "a pawn pinned on its file advances"
        );
        assert_eq!(
            destinations("4k3/8/8/8/8/2b5/3P4/4K3 w - - 0 1", Square::D2),
            [Square::C3],
            "a pawn pinned on a diagonal only takes its pinner"
        );
        assert!(
            destinations("4k3/8/8/8/8/8/rP2K3/8 w - - 0 1", Square::B2).is_empty(),
            "a pawn pinned on its rank"
        );
    }

    /// Under a single check the move must capture the checker, block it, or move the king to a safe square (FIDE Laws, Articles 3.9 and 3.10).
    #[test]
    fn a_single_check_is_answered_by_capturing_blocking_or_moving_the_king() {
        assert_eq!(
            moves("4k3/8/8/8/8/2B5/2NP4/r3K3 w - - 0 1"),
            [
                (Square::E1, Square::E2, None),
                (Square::E1, Square::F2, None),
                (Square::C2, Square::A1, None),
                (Square::C3, Square::A1, None),
            ]
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>()
        );
        assert_eq!(
            destinations("4k3/8/8/8/8/8/2N5/r3K3 w - - 0 1", Square::C2),
            [Square::A1],
            "a knight may only capture"
        );
        let blocks = destinations("4k3/8/8/8/8/8/3R4/r3K3 w - - 0 1", Square::D2);
        assert_eq!(blocks, [Square::D1], "a rook may only step between");
        assert_eq!(
            destinations("4k3/8/8/8/8/8/2P5/1r2K3 w - - 0 1", Square::C2),
            Vec::<Square>::new(),
            "a pawn that neither blocks nor captures"
        );
        assert_eq!(
            destinations("4k3/8/8/8/8/8/3P4/r3K3 w - - 0 1", Square::D2),
            Vec::<Square>::new()
        );
    }

    /// Under a double check only the king moves (FIDE Laws, Article 3.9).
    #[test]
    fn under_a_double_check_only_the_king_moves() {
        assert_eq!(
            moves("4k3/8/8/8/8/2B2n2/8/r3K3 w - - 0 1"),
            [(Square::E1, Square::E2, None), (Square::E1, Square::F2, None)]
        );
    }

    /// The king never moves to an attacked square, along the line of a slider checking it, or onto a defended piece (FIDE Laws, Articles 3.8.1 and 3.9).
    #[test]
    fn the_king_never_steps_into_check() {
        assert_eq!(
            moves("4k3/8/8/8/8/2b5/3q4/4K3 w - - 0 1"),
            [(Square::E1, Square::F1, None)]
        );
        assert_eq!(
            destinations("4k3/8/8/8/8/8/8/r3K3 w - - 0 1", Square::E1),
            [Square::D2, Square::E2, Square::F2]
        );
        assert_eq!(
            destinations("8/8/8/8/8/2k5/8/K7 w - - 0 1", Square::A1),
            [Square::B1, Square::A2]
        );
    }

    /// Pawns advance one square, two from their starting rank when both are free, capture diagonally forward, and promote on the last rank to a queen, a rook, a bishop or a knight (FIDE Laws, Articles 3.7.1 to 3.7.5).
    #[test]
    fn pawns_advance_capture_and_promote() {
        assert_eq!(
            destinations("4k3/8/8/8/8/8/4P3/4K3 w - - 0 1", Square::E2),
            [Square::E3, Square::E4]
        );
        assert!(
            destinations("4k3/8/8/8/8/4n3/4P3/4K3 w - - 0 1", Square::E2).is_empty(),
            "blocked at once"
        );
        assert_eq!(
            destinations("4k3/8/8/8/4n3/8/4P3/4K3 w - - 0 1", Square::E2),
            [Square::E3],
            "blocked on the fourth rank"
        );
        assert_eq!(
            destinations("4k3/8/8/8/8/4P3/8/4K3 w - - 0 1", Square::E3),
            [Square::E4],
            "one square off the starting rank"
        );
        assert_eq!(
            destinations("4k3/4p3/8/8/8/8/8/4K3 b - - 0 1", Square::E7),
            [Square::E5, Square::E6],
            "Black advances down the board"
        );
        assert_eq!(
            destinations("4k3/8/8/8/8/3b1b2/4P3/4K3 w - - 0 1", Square::E2),
            [Square::E3, Square::E4, Square::D3, Square::F3]
                .into_iter()
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect::<Vec<_>>()
        );
        let promotions: Vec<_> = moves("r1n1k3/1P6/8/8/8/8/8/4K3 w - - 0 1")
            .into_iter()
            .filter(|(origin, _, _)| *origin == Square::B7)
            .collect();
        assert_eq!(promotions.len(), 12, "an advance and two captures, each to four roles");
        for destination in [Square::A8, Square::B8, Square::C8] {
            for role in [Role::Queen, Role::Rook, Role::Bishop, Role::Knight] {
                assert!(
                    promotions.contains(&(Square::B7, destination, Some(role))),
                    "{destination} {role:?}"
                );
            }
        }
        let captures = position("r1n1k3/1P6/8/8/8/8/8/4K3 w - - 0 1").legal_moves();
        assert!(
            captures
                .iter()
                .filter(|found| found.destination() == Square::A8)
                .all(|found| found.capture() == Some(Role::Rook))
        );
        assert!(
            captures
                .iter()
                .filter(|found| found.destination() == Square::B8)
                .all(|found| found.capture().is_none())
        );
    }

    /// Each move names the role that moves and the role it captures.
    #[test]
    fn each_move_names_its_role_and_capture() {
        for found in &position("4k3/8/8/3p4/4N3/8/8/4K3 w - - 0 1").legal_moves() {
            let role = if found.origin() == Square::E4 {
                Role::Knight
            } else {
                Role::King
            };
            assert_eq!(found.role(), role);
            let capture = (found.destination() == Square::D5).then_some(Role::Pawn);
            assert_eq!(found.capture(), capture);
        }
    }

    /// The setups of random positions with castling rights and en passant squares, or without them.
    pub(super) fn random_positions(seed: u64, count: usize, keep_rights: bool, keep_en_passant: bool) -> Vec<Position> {
        let mut generator = Xorshift::new(seed);
        let mut positions = Vec::new();
        while positions.len() < count {
            let mut setup: Setup = random_setup(&mut generator);
            if !keep_rights {
                setup.set_castling_rights(CastlingRights::NONE);
            }
            if !keep_en_passant {
                setup.set_en_passant_square(None).unwrap();
            }
            if let Ok(position) = Position::from_setup_lenient(setup) {
                positions.push(position);
            }
        }
        positions
    }

    /// The legal moves of `position` as naive tuples, sorted.
    pub(super) fn tuples(position: &Position) -> Vec<naive::MoveTuple> {
        let mut found: Vec<_> = position
            .legal_moves()
            .iter()
            .map(|found| {
                (
                    found.origin(),
                    found.destination(),
                    found.role(),
                    found.capture(),
                    found.promotion(),
                    found.is_en_passant(),
                    found.is_castling(),
                )
            })
            .collect();
        found.sort();
        found
    }

    /// On random positions without castling rights or en passant squares, the moves are those found naively: walked square by square and kept when the king is safe after them.
    #[test]
    fn the_moves_agree_with_the_naive_ones_without_castling_or_en_passant() {
        for position in random_positions(0x6E4E_4A71_0000_0010, 4_000, false, false) {
            assert_eq!(
                tuples(&position),
                naive::legal_moves(&position.into_setup()),
                "{}",
                position.fen()
            );
        }
    }

    #[test]
    fn is_legal_accepts_exactly_the_legal_moves() {
        let start = Position::starting();
        let other = position("4k3/8/8/8/8/8/8/R3K2R w - - 0 1");
        for found in &start.legal_moves() {
            assert!(start.is_legal(found));
            assert!(!other.is_legal(found));
        }
        for found in &other.legal_moves() {
            assert!(!start.is_legal(found));
        }
    }

    /// The castlings of `fen`, as the king's destinations, sorted.
    fn castlings(fen: &str) -> Vec<Square> {
        let mut found: Vec<_> = position(fen)
            .legal_moves()
            .iter()
            .filter(|found| found.is_castling())
            .map(Move::destination)
            .collect();
        found.sort();
        found
    }

    /// Castling needs the right, the squares between king and rook empty, the king not in check, and neither the square it crosses nor the one it reaches attacked; an attack on the rook or on b1 or b8 does not prevent it (FIDE Laws, Article 3.8.2).
    #[test]
    fn castling_follows_article_3_8_2() {
        assert_eq!(
            castlings("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1"),
            [Square::C1, Square::G1]
        );
        assert_eq!(
            castlings("r3k2r/8/8/8/8/8/8/R3K2R b KQkq - 0 1"),
            [Square::C8, Square::G8]
        );
        assert!(
            castlings("r3k2r/8/8/8/8/8/8/R3K2R w - - 0 1").is_empty(),
            "without the rights"
        );
        assert_eq!(
            castlings("r3k2r/8/8/8/8/8/8/R3K2R w Kkq - 0 1"),
            [Square::G1],
            "one right"
        );
        assert_eq!(
            castlings("r3k2r/8/8/8/8/8/8/RN2K2R w KQkq - 0 1"),
            [Square::G1],
            "b1 occupied"
        );
        assert_eq!(
            castlings("r3k2r/8/8/8/8/8/8/R3KB1R w KQkq - 0 1"),
            [Square::C1],
            "f1 occupied"
        );
        assert!(castlings("r3k2r/8/8/8/8/8/4r3/R3K2R w KQ - 0 1").is_empty(), "in check");
        assert_eq!(
            castlings("r3kr2/8/8/8/8/8/8/R3K2R w KQq - 0 1"),
            [Square::C1],
            "f1 attacked"
        );
        assert_eq!(
            castlings("r3k1r1/8/8/8/8/8/8/R3K2R w KQq - 0 1"),
            [Square::C1],
            "g1 attacked"
        );
        assert_eq!(
            castlings("3rk2r/8/8/8/8/8/8/R3K2R w KQk - 0 1"),
            [Square::G1],
            "d1 attacked"
        );
        assert_eq!(
            castlings("2r1k2r/8/8/8/8/8/8/R3K2R w KQk - 0 1"),
            [Square::G1],
            "c1 attacked"
        );
        assert_eq!(
            castlings("1r2k2r/8/8/8/8/8/8/R3K2R w KQk - 0 1"),
            [Square::C1, Square::G1],
            "b1 attacked"
        );
        assert_eq!(
            castlings("r3k2r/7r/8/8/8/8/8/R3K2R w KQkq - 0 1"),
            [Square::C1, Square::G1],
            "h1 attacked"
        );
        let moves = position("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1").legal_moves();
        for castling in moves.iter().filter(|found| found.is_castling()) {
            assert_eq!(castling.origin(), Square::E1);
            assert_eq!(castling.role(), Role::King);
            assert_eq!(castling.capture(), None);
            let side = if castling.destination() == Square::G1 {
                CastlingSide::King
            } else {
                CastlingSide::Queen
            };
            assert_eq!(castling.castling_side(), Some(side));
        }
    }

    /// On random positions with castling rights, the moves are those found naively, castling included.
    #[test]
    fn the_moves_agree_with_the_naive_ones_with_castling() {
        let mut castlings = 0;
        for position in random_positions(0xCA57_1E00_0000_0010, 15_000, true, false) {
            let found = tuples(&position);
            castlings += position
                .legal_moves()
                .iter()
                .filter(|found| found.is_castling())
                .count();
            assert_eq!(found, naive::legal_moves(&position.into_setup()), "{}", position.fen());
        }
        assert!(castlings > 120, "{castlings} castlings met");
    }

    /// The en passant captures of `fen`, as their origins, sorted.
    fn en_passant_origins(fen: &str) -> Vec<Square> {
        let mut found: Vec<_> = position(fen)
            .legal_moves()
            .iter()
            .filter(|found| found.is_en_passant())
            .map(Move::origin)
            .collect();
        found.sort();
        found
    }

    /// A pawn beside one that has just advanced two squares takes it as if it had advanced one, on the next move only, when its king is safe after it (FIDE Laws, Articles 3.7.4.1 and 3.9).
    #[test]
    fn en_passant_follows_article_3_7_4_1() {
        assert_eq!(en_passant_origins("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1"), [Square::E5]);
        assert_eq!(
            en_passant_origins("4k3/8/8/8/3Pp3/8/8/4K3 b - d3 0 1"),
            [Square::E4],
            "Black takes"
        );
        assert_eq!(
            en_passant_origins("4k3/8/8/2PpP3/8/8/8/4K3 w - d6 0 1"),
            [Square::C5, Square::E5],
            "two pawns take"
        );
        assert!(
            en_passant_origins("4k3/8/8/3pP3/8/8/8/4K3 w - - 0 1").is_empty(),
            "without the square"
        );
        assert!(
            en_passant_origins("8/8/8/K2pP2r/8/8/8/4k3 w - d6 0 1").is_empty(),
            "both pawns leave the rank of the king and a rook"
        );
        assert!(
            en_passant_origins("4k3/6b1/8/3pP3/8/2K5/8/8 w - d6 0 1").is_empty(),
            "a pawn pinned on a diagonal leaves it"
        );
        assert_eq!(
            en_passant_origins("4k3/2b5/8/3pP3/8/6K1/8/8 w - d6 0 1"),
            [Square::E5],
            "a pinned pawn taking along its pin"
        );
        assert_eq!(
            en_passant_origins("8/8/8/3pP3/4K3/8/8/k7 w - d6 0 1"),
            [Square::E5],
            "taking the pawn that gives check"
        );
        assert!(
            en_passant_origins("8/8/8/3pP3/8/8/8/r3K2k w - d6 0 1").is_empty(),
            "a check from another piece"
        );
        assert_eq!(
            en_passant_origins("k7/4K3/8/3pP3/1b6/8/8/8 w - d6 0 1"),
            [Square::E5],
            "landing between a bishop and the king"
        );
        let capture = position("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1")
            .legal_moves()
            .iter()
            .find(|found| found.is_en_passant())
            .unwrap();
        assert_eq!(
            (capture.destination(), capture.role(), capture.capture()),
            (Square::D6, Role::Pawn, Some(Role::Pawn))
        );
    }

    /// Random positions where the side not to move has just advanced a pawn two squares, often beside pawns of the side to move, with castling rights where the board allows them.
    fn random_en_passant_positions(seed: u64, count: usize) -> Vec<Position> {
        let mut generator = Xorshift::new(seed);
        let mut positions = Vec::new();
        while positions.len() < count {
            let mut setup: Setup = random_setup(&mut generator);
            setup.set_en_passant_square(None).unwrap();
            let mover = setup.side_to_move();
            let (passed_rank, landing_rank, origin_rank) = if mover == Color::White { (5, 4, 6) } else { (2, 3, 1) };
            let file = generator.below(8);
            let at = |file: usize, rank: usize| Square::new(File::ALL[file], Rank::ALL[rank]);
            let mut board = setup.board();
            board.remove_piece(at(file, passed_rank));
            board.remove_piece(at(file, origin_rank));
            board.set_piece(at(file, landing_rank), Piece::new(!mover, Role::Pawn));
            for neighbour in [file.wrapping_sub(1), file + 1] {
                if neighbour < 8 && generator.below(3) != 0 {
                    board.set_piece(at(neighbour, landing_rank), Piece::new(mover, Role::Pawn));
                }
            }
            setup.set_board(board);
            setup.set_en_passant_square(Some(at(file, passed_rank))).unwrap();
            if let Ok(position) = Position::from_setup_lenient(setup) {
                positions.push(position);
            }
        }
        positions
    }

    /// On random positions just after a two-square advance, the moves are those found naively, en passant and castling included.
    #[test]
    fn the_moves_agree_with_the_naive_ones_with_en_passant() {
        let mut captures = 0;
        for position in random_en_passant_positions(0xE9A5_5A47_0000_0010, 6_000) {
            captures += position
                .legal_moves()
                .iter()
                .filter(|found| found.is_en_passant())
                .count();
            assert_eq!(
                tuples(&position),
                naive::legal_moves(&position.into_setup()),
                "{}",
                position.fen()
            );
        }
        assert!(captures > 1_000, "{captures} en passant captures met");
    }

    fn legal_square(fen: &str) -> Option<Square> {
        position(fen).legal_en_passant_square()
    }

    /// The en passant square counts only when a pawn of the side to move can take there legally (FIDE Laws, Articles 3.7.4.1 and 3.9).
    #[test]
    fn the_legal_en_passant_square_needs_a_legal_capture() {
        assert_eq!(legal_square("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1"), Some(Square::D6));
        assert_eq!(
            legal_square("4k3/8/8/8/3Pp3/8/8/4K3 b - d3 0 1"),
            Some(Square::D3),
            "Black takes"
        );
        assert_eq!(
            legal_square("4k3/8/8/3pP3/8/8/8/4K3 w - - 0 1"),
            None,
            "no en passant square"
        );
        assert_eq!(
            legal_square("4k3/8/8/3p4/8/8/8/4K3 w - d6 0 1"),
            None,
            "no pawn beside the pushed pawn"
        );
        assert_eq!(
            legal_square("4k3/8/8/2p1P3/8/8/8/4K3 w - c6 0 1"),
            None,
            "a pawn two files away"
        );
        assert_eq!(
            legal_square("4k3/6b1/8/3pP3/8/2K5/8/8 w - d6 0 1"),
            None,
            "the capturer pinned on a diagonal"
        );
        assert_eq!(
            legal_square("8/8/8/K2pP2r/8/8/8/4k3 w - d6 0 1"),
            None,
            "both pawns leave the rank of the king and a rook"
        );
        assert_eq!(
            legal_square("4k3/6b1/8/2PpP3/8/2K5/8/8 w - d6 0 1"),
            Some(Square::D6),
            "two capturers, one pinned"
        );
        assert_eq!(
            legal_square("8/8/8/3pP3/4K3/8/8/k7 w - d6 0 1"),
            Some(Square::D6),
            "taking the pawn that gives check"
        );
        assert_eq!(
            legal_square("8/8/8/3pP3/8/8/8/r3K2k w - d6 0 1"),
            None,
            "a check by another piece"
        );
        assert_eq!(
            legal_square("8/8/8/3pP3/4K3/8/8/k3r3 w - d6 0 1"),
            None,
            "a double check"
        );
    }

    /// On random positions just after a two-square advance, the legal en passant square is there exactly when the naive generator finds an en passant capture.
    #[test]
    fn the_legal_en_passant_square_agrees_with_the_naive_moves() {
        let mut legal = 0;
        for position in random_en_passant_positions(0x1E6A_1E95_0000_0012, 6_000) {
            let naive_captures = naive::legal_moves(&position.into_setup()).iter().any(|found| found.5);
            assert_eq!(
                position.legal_en_passant_square().is_some(),
                naive_captures,
                "{}",
                position.fen()
            );
            if naive_captures {
                assert_eq!(position.legal_en_passant_square(), position.en_passant_square());
                legal += 1;
            }
        }
        assert!(legal > 1_000 && legal < 6_000, "{legal} legal en passant squares");
    }
}
