//! Legal move generation: the moves of a position that leave the mover's king safe.
//!
//! Legality is settled while generating, never by playing a move and testing it (`docs/design.md`). Two masks do it, from what the position caches: under a single check, a piece other than the king may only capture the checker or step between it and the king; a pinned piece may only move along the line through its king and its pinner. Under a double check only the king moves. The king's own destinations are tested with the king taken off the board, so it cannot step away along the line of a slider that checks it.

use crate::attacks::{
    attackers, attackers_through, between, bishop_attacks, bishop_rays, king_attacks, knight_attacks, line,
    pawn_attacks, queen_attacks, rook_attacks, rook_rays,
};
use crate::moves::PROMOTIONS;
use crate::{Bitboard, Board, CastlingSide, Color, File, Move, MoveList, Piece, Position, Rank, Role, Square};

mod parts;

impl Position {
    /// The legal moves of the side to move (FIDE Laws, Articles 3.1 to 3.9), in an unspecified order.
    ///
    /// ```
    /// use lucena::Position;
    ///
    /// let moves = Position::starting().legal_moves();
    /// assert_eq!(moves.len(), 20);
    /// assert!(moves.iter().all(|candidate| candidate.origin().rank() <= lucena::Rank::Second));
    /// ```
    #[must_use]
    pub fn legal_moves(&self) -> MoveList {
        let mut moves = MoveList::new(self.board());
        generate(self, Bitboard::FULL, Bitboard::FULL, &mut moves);
        moves
    }

    /// The en passant square, when a pawn of the side to move can take there legally (FIDE Laws, Articles 3.7.4.1 and 3.9); otherwise `None`.
    ///
    /// [`Position::en_passant_square`] gives the square after every advance of two squares, as FEN writes it (decision 0002); this one only when the capture is a legal move, which is when the position differs from the same one without it (FIDE Laws, Article 9.2.3).
    ///
    /// ```
    /// use lucena::{Position, Square};
    ///
    /// let no_capturer = Position::from_fen("4k3/8/8/3p4/8/8/8/4K3 w - d6 0 2")?;
    /// assert_eq!(no_capturer.en_passant_square(), Some(Square::D6));
    /// assert_eq!(no_capturer.legal_en_passant_square(), None);
    ///
    /// let capturer = Position::from_fen("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 2")?;
    /// assert_eq!(capturer.legal_en_passant_square(), Some(Square::D6));
    /// # Ok::<(), lucena::FenError>(())
    /// ```
    #[must_use]
    pub fn legal_en_passant_square(&self) -> Option<Square> {
        let board = self.board();
        let mover = self.side_to_move();
        let king = board.by_piece(Piece::new(mover, Role::King)).first()?;
        let origins = legal_en_passant_origins(self, &board, king, mover, Bitboard::FULL);
        self.en_passant_square().filter(|_| !origins.is_empty())
    }

    /// Whether `chess_move` is one of the legal moves of this position: equal to one of them in every part, its captured role and its kind included, so a move of another position with the same squares but a different capture is not legal here.
    ///
    /// The move is judged alone, under the same check and pin masks as [`Position::legal_moves`]: no other move is generated.
    ///
    /// ```
    /// use lucena::{Position, Uci};
    ///
    /// let start = Position::starting();
    /// let advance = Uci::parse("e2e4")?.to_move(&start)?;
    /// assert!(start.is_legal(advance));
    /// assert!(!start.play(advance)?.is_legal(advance));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn is_legal(&self, chess_move: Move) -> bool {
        let board = self.board_reference();
        let mover = self.side_to_move();
        let (origin, destination, role) = (chess_move.origin(), chess_move.destination(), chess_move.role());
        if !board.by_piece(Piece::new(mover, role)).contains(origin) {
            return false;
        }
        if role == Role::King {
            return self.is_legal_for_king(chess_move);
        }
        let Some(masks) = Masks::of(self) else {
            return false;
        };
        if chess_move.is_en_passant() {
            return self.en_passant_square() == Some(destination)
                && legal_en_passant_origins(self, board, masks.king, mover, Bitboard::FULL).contains(origin);
        }
        // Under a double check only the king moves.
        if masks.checkers.count() > 1
            || !masks.allowed(origin).contains(destination)
            || !captures_what_stands_there(board, chess_move)
        {
            return false;
        }
        if role == Role::Pawn {
            return one_pawn_reach(board, mover, origin).contains(destination)
                && promotes_as_it_must(mover, destination, chess_move.promotion());
        }
        !chess_move.is_promotion() && reaches(role, origin, destination, masks.occupied)
    }

    /// [`Position::is_legal`] for a move of the king that stands on its origin: only its destination is tested, or its castling.
    fn is_legal_for_king(&self, chess_move: Move) -> bool {
        let board = self.board_reference();
        let mover = self.side_to_move();
        let (king, destination) = (chess_move.origin(), chess_move.destination());
        if chess_move.is_castling() {
            return self.checkers().is_empty()
                && castling_destinations(self, board, king, mover, Bitboard::FULL).contains(destination);
        }
        (king_attacks(king) & !board.by_color(mover)).contains(destination)
            && !chess_move.is_promotion()
            && captures_what_stands_there(board, chess_move)
            && attackers_through(board, destination, !mover, board.occupied().without(king)).is_empty()
    }

    /// The legal moves of the piece of the side to move on `origin`, the same as [`Position::legal_moves`] gives from that square: none when the square holds no such piece.
    pub(crate) fn moves_from(&self, origin: Square) -> MoveList {
        let mut moves = MoveList::new(self.board());
        generate_from(self, origin, Bitboard::FULL, &mut moves);
        moves
    }

    /// The squares of the pieces of `role`, a knight, a bishop, a rook or a queen of the side to move, that may legally go to `destination`: the same origins [`Position::legal_moves`] gives that role's moves to that square, found from the destination without generating a move.
    ///
    /// The piece's own attacks are read from the destination, as attacks are symmetric, and kept under the masks of the whole generation: nothing under a double check or when the destination is neither a capture of the checker nor between it and the king; a pinned piece only when the destination lies on the line of its pin. Empty for a pawn or a king.
    pub(crate) fn origins_to(&self, role: Role, destination: Square) -> Bitboard {
        let Some(masks) = Masks::of(self) else {
            return Bitboard::EMPTY;
        };
        if masks.checkers.count() > 1 || !masks.targets.contains(destination) {
            return Bitboard::EMPTY;
        }
        let reaching = match role {
            Role::Knight => knight_attacks(destination),
            Role::Bishop => bishop_attacks(destination, masks.occupied),
            Role::Rook => rook_attacks(destination, masks.occupied),
            Role::Queen => queen_attacks(destination, masks.occupied),
            Role::Pawn | Role::King => return Bitboard::EMPTY,
        } & self.board_reference().by_piece(Piece::new(self.side_to_move(), role));
        let mut origins = reaching - masks.pinned;
        for pinned in reaching & masks.pinned {
            if line(masks.king, pinned).contains(destination) {
                origins.insert(pinned);
            }
        }
        origins
    }

    /// The legal move of the pawn of the side to move on `origin` to `destination`, promoting to `promotion`, en passant aside: the same move [`Position::legal_moves`] gives, found without generating a move. `None` when there is none: no pawn of the side to move on `origin`, a destination it cannot reach or that leaves its king in check, a promotion missing on the last rank or given elsewhere, and any en passant capture, which [`Position::moves_from`] judges.
    pub(crate) fn pawn_move_to(&self, origin: Square, destination: Square, promotion: Option<Role>) -> Option<Move> {
        let board = self.board_reference();
        let mover = self.side_to_move();
        if board.piece_at(origin) != Some(Piece::new(mover, Role::Pawn)) {
            return None;
        }
        let masks = Masks::of(self)?;
        // Under a double check only the king moves.
        if masks.checkers.count() > 1
            || !(one_pawn_reach(board, mover, origin) & masks.allowed(origin)).contains(destination)
        {
            return None;
        }
        promotes_as_it_must(mover, destination, promotion)
            .then(|| Move::normal(origin, destination, Role::Pawn, board.role_at(destination), promotion))
    }
}

/// Whether a knight, a bishop, a rook or a queen on `origin` attacks `destination` past the `occupied` squares: the knight by its jumps, the others when they reach it on an empty board and nothing stands between.
fn reaches(role: Role, origin: Square, destination: Square, occupied: Bitboard) -> bool {
    let lines = match role {
        Role::Knight => return knight_attacks(origin).contains(destination),
        Role::Bishop => bishop_rays(origin),
        Role::Rook => rook_rays(origin),
        _ => bishop_rays(origin) | rook_rays(origin),
    };
    lines.contains(destination) && (between(origin, destination) & occupied).is_empty()
}

/// Whether the role `chess_move` captures is the one standing on its destination, or nothing on an empty square; en passant, whose pawn stands elsewhere, aside.
fn captures_what_stands_there(board: &Board, chess_move: Move) -> bool {
    match chess_move.capture() {
        Some(role) => board.by_role(role).contains(chess_move.destination()),
        None => !board.occupied().contains(chess_move.destination()),
    }
}

/// Whether a pawn of `mover` going to `destination` promotes to `promotion` as it must: to a queen, a rook, a bishop or a knight on the last rank, to nothing elsewhere (FIDE Laws, Article 3.7.5.1).
fn promotes_as_it_must(mover: Color, destination: Square, promotion: Option<Role>) -> bool {
    let last_rank = if mover == Color::White {
        Rank::Eighth
    } else {
        Rank::First
    };
    match promotion {
        None => destination.rank() != last_rank,
        Some(role) => destination.rank() == last_rank && PROMOTIONS.contains(&role),
    }
}

/// Adds the legal moves of `position` from a square of `origins` to a square of `destinations` to `list`.
#[expect(
    clippy::inline_always,
    reason = "the full generation is this one with every square, which costs it nothing only once inlined there (just performance)"
)]
#[inline(always)]
fn generate(position: &Position, origins: Bitboard, destinations: Bitboard, list: &mut MoveList) {
    let board = position.board_reference();
    let mover = position.side_to_move();
    // A position always has a king of each side: validation checks it.
    let Some(king) = board.by_piece(Piece::new(mover, Role::King)).first() else {
        return;
    };
    let checkers = position.checkers();
    if origins.contains(king) {
        let mut king_reach = king_destinations(board, king, mover, destinations);
        if checkers.is_empty() {
            king_reach |= castling_destinations(position, board, king, mover, destinations);
        }
        list.push_moves(king, Role::King, king_reach);
    }
    if checkers.count() > 1 {
        return;
    }
    let targets = match checkers.first() {
        Some(checker) => between(king, checker).with(checker),
        None => Bitboard::FULL,
    } & !board.by_color(mover)
        & destinations;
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
    let ours = board.by_color(mover) & origins;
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
    let pawns = board.by_role(Role::Pawn) & ours;
    pawn_moves(board, king, mover, pawns, targets, pinned, list);
    if position
        .en_passant_square()
        .is_some_and(|square| destinations.contains(square))
    {
        en_passant_moves(position, board, king, origins, list);
    }
}

/// What judging one move reads from a position before it looks at the piece: the mover's king, the squares a piece other than the king may go to (all but the mover's own, or under a single check those that capture the checker or block it), the pinned pieces, and the occupied squares; the same masks [`generate`] computes.
struct Masks {
    king: Square,
    checkers: Bitboard,
    targets: Bitboard,
    pinned: Bitboard,
    occupied: Bitboard,
}

impl Masks {
    /// The masks of `position`, or `None` for a position without a king of the side to move, which validation never accepts.
    fn of(position: &Position) -> Option<Masks> {
        let board = position.board_reference();
        let mover = position.side_to_move();
        let king = board.by_piece(Piece::new(mover, Role::King)).first()?;
        let checkers = position.checkers();
        let targets = match checkers.first() {
            Some(checker) => between(king, checker).with(checker),
            None => Bitboard::FULL,
        } & !board.by_color(mover);
        Some(Masks {
            king,
            checkers,
            targets,
            pinned: position.pinned(),
            occupied: board.occupied(),
        })
    }

    /// The squares the piece on `origin` may go to: the targets, and along its pin line when it is pinned.
    fn allowed(&self, origin: Square) -> Bitboard {
        if self.pinned.contains(origin) {
            line(self.king, origin) & self.targets
        } else {
            self.targets
        }
    }
}

/// Adds the legal moves of the piece of the side to move on `origin` to a square of `destinations` to `list`, the same as those [`generate`] gives from that square alone, with fewer instructions: nothing when the square holds no piece of the side to move.
// Out of line: inlined, its list and its boards enlarge the stack frame of its callers, which a UCI move of a pawn, judged without a list, would pay for.
#[inline(never)]
fn generate_from(position: &Position, origin: Square, destinations: Bitboard, list: &mut MoveList) {
    let board = position.board_reference();
    let mover = position.side_to_move();
    let Some(piece) = board.piece_at(origin).filter(|piece| piece.color() == mover) else {
        return;
    };
    let role = piece.role();
    if role == Role::King {
        let mut reach = king_destinations(board, origin, mover, destinations);
        if position.checkers().is_empty() {
            reach |= castling_destinations(position, board, origin, mover, destinations);
        }
        list.push_moves(origin, Role::King, reach);
        return;
    }
    let Some(masks) = Masks::of(position) else {
        return;
    };
    // Under a double check only the king moves.
    if masks.checkers.count() > 1 {
        return;
    }
    let allowed = masks.allowed(origin) & destinations;
    let occupied = masks.occupied;
    let reach = match role {
        Role::Pawn => {
            one_pawn_moves(board, mover, origin, allowed, list);
            // Only a pawn beside the passed pawn can take it: the board is copied to judge the capture only then.
            if let Some(destination) = position.en_passant_square()
                && (pawn_attacks(mover, origin) & destinations).contains(destination)
                && legal_en_passant_origins(position, board, masks.king, mover, Bitboard::FULL).contains(origin)
            {
                list.push_en_passant(origin, destination);
            }
            return;
        }
        // A pinned knight keeps no move: its attacks never lie on its pin line.
        Role::Knight => knight_attacks(origin),
        Role::Bishop => bishop_attacks(origin, occupied),
        Role::Rook => rook_attacks(origin, occupied),
        _ => queen_attacks(origin, occupied),
    };
    list.push_moves(origin, role, reach & allowed);
}

/// The en passant captures onto the position's en passant square (FIDE Laws, Article 3.7.4.1), by a pawn of `origins`, that leave the mover's king safe.
fn en_passant_moves(position: &Position, board: &Board, king: Square, origins: Bitboard, list: &mut MoveList) {
    let Some(destination) = position.en_passant_square() else {
        return;
    };
    for origin in legal_en_passant_origins(position, board, king, position.side_to_move(), origins) {
        list.push_en_passant(origin, destination);
    }
}

/// The squares of the mover's pawns, among `origins`, that can take en passant without leaving their king in check (FIDE Laws, Articles 3.7.4.1 and 3.9).
///
/// En passant is the one move that removes a piece from a square other than its destination: it can uncover the king along the rank of both pawns, or answer a check by taking the pawn that gives it. So each capture is judged on the board after it, with no mask; this judgement holds under a double check too, which no capture answers.
fn legal_en_passant_origins(
    position: &Position,
    board: &Board,
    king: Square,
    mover: Color,
    origins: Bitboard,
) -> Bitboard {
    let Some(destination) = position.en_passant_square() else {
        return Bitboard::EMPTY;
    };
    let mut legal = Bitboard::EMPTY;
    for origin in pawn_attacks(!mover, destination) & board.by_piece(Piece::new(mover, Role::Pawn)) & origins {
        let mut after = *board;
        after.remove_piece(origin);
        after.remove_piece(Square::new(destination.file(), origin.rank()));
        after.set_piece(destination, Piece::new(mover, Role::Pawn));
        if attackers(&after, king, !mover).is_empty() {
            legal.insert(origin);
        }
    }
    legal
}

/// The king's steps to the squares of `destinations` no opposing piece attacks, the king taken off the board first.
#[expect(
    clippy::inline_always,
    reason = "called by both full generation and the moves of one piece; without it the full generation keeps the call and lists the moves up to 20 % slower (just bench)"
)]
#[inline(always)]
fn king_destinations(board: &Board, king: Square, mover: Color, destinations: Bitboard) -> Bitboard {
    let without_king = board.occupied().without(king);
    let mut reach = Bitboard::EMPTY;
    for destination in king_attacks(king) & !board.by_color(mover) & destinations {
        if attackers_through(board, destination, !mover, without_king).is_empty() {
            reach.insert(destination);
        }
    }
    reach
}

/// The king's destinations, among `destinations`, when castling on each side the mover still has the right to, its king not in check (FIDE Laws, Article 3.8.2): the squares between king and rook empty, and neither the square the king crosses nor the one it reaches attacked.
///
/// A right held means its king and rook stand on their starting squares: validation checks it.
#[expect(
    clippy::inline_always,
    reason = "called by both full generation and the moves of one piece; without it the full generation keeps the call and lists the moves up to 20 % slower (just bench)"
)]
#[inline(always)]
fn castling_destinations(
    position: &Position,
    board: &Board,
    king: Square,
    mover: Color,
    destinations: Bitboard,
) -> Bitboard {
    let mut reach = Bitboard::EMPTY;
    let rank = king.rank();
    let occupied = board.occupied();
    for (side, rook_file, crossed_file, destination_file) in [
        (CastlingSide::King, File::H, File::F, File::G),
        (CastlingSide::Queen, File::A, File::D, File::C),
    ] {
        if !position.castling_rights().contains(mover, side) {
            continue;
        }
        let rook = Square::new(rook_file, rank);
        let crossed = Square::new(crossed_file, rank);
        let destination = Square::new(destination_file, rank);
        let safe = |square: Square| attackers(board, square, !mover).is_empty();
        if destinations.contains(destination)
            && (between(king, rook) & occupied).is_empty()
            && safe(crossed)
            && safe(destination)
        {
            reach.insert(destination);
        }
    }
    reach
}

/// The advances of one and two squares of `pawns`, of the side to move, and their captures, promoting when they reach the last rank.
///
/// The pawns not pinned move together, as sets shifted by one step: an advance of one square, of two, a capture towards the a-file and one towards the h-file. A pinned pawn moves alone, along its pin line.
#[expect(
    clippy::inline_always,
    reason = "the generation has two copies, of every move and of a part; out of line, the full one runs 2 % more instructions (just performance)"
)]
#[inline(always)]
fn pawn_moves(
    board: &Board,
    king: Square,
    mover: Color,
    pawns: Bitboard,
    targets: Bitboard,
    pinned: Bitboard,
    list: &mut MoveList,
) {
    let empty = !board.occupied();
    let opponents = board.by_color(!mover);
    for origin in pawns & pinned {
        one_pawn_moves(board, mover, origin, line(king, origin) & targets, list);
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

/// The moves of the one pawn on `origin` to the squares of `allowed`, en passant aside: a pinned pawn's in a full generation, along its pin line, and any pawn's when the moves of one square are generated.
fn one_pawn_moves(board: &Board, mover: Color, origin: Square, allowed: Bitboard, list: &mut MoveList) {
    let last_but_one = if mover == Color::White {
        Rank::Seventh
    } else {
        Rank::Second
    };
    let reach = one_pawn_reach(board, mover, origin) & allowed;
    if origin.rank() == last_but_one {
        list.push_promotions(origin, reach);
    } else {
        list.push_moves(origin, Role::Pawn, reach);
    }
}

/// The squares the pawn of `mover` on `origin` reaches, its king's safety and en passant aside: the enemy pieces it attacks, the square ahead when empty, and from its starting rank the square two ahead when both are empty.
fn one_pawn_reach(board: &Board, mover: Color, origin: Square) -> Bitboard {
    let (forward, starting_rank) = if mover == Color::White {
        (1, Rank::Second)
    } else {
        (-1, Rank::Seventh)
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
    reach
}

#[cfg(test)]
mod tests {
    use crate::random::{Xorshift, random_setup};
    use crate::{
        Bitboard, CastlingRights, CastlingSide, Color, File, Move, MoveList, Piece, Position, Rank, Role, Setup,
        Square, naive,
    };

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
        list_tuples(&position.legal_moves())
    }

    /// The moves of `list` as naive tuples, sorted.
    pub(super) fn list_tuples(list: &MoveList) -> Vec<naive::MoveTuple> {
        let mut found: Vec<_> = list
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

    /// The Chess Programming Wiki's six perft positions ("Perft Results"), whose castlings, en passant captures, promotions and pins the tests of legality start from.
    const WIKI_POSITIONS: [&str; 6] = [
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
        "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
        "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
        "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
    ];

    /// Every move of the forms a list can hold from the pieces of the side to move: to every square, with the piece's role or a wrong one, capturing nothing or any role, promoting to nothing or any role, and as en passant and as castling.
    fn candidates(position: &Position) -> Vec<Move> {
        let board = position.board();
        let roles = [
            None,
            Some(Role::Pawn),
            Some(Role::Knight),
            Some(Role::Bishop),
            Some(Role::Rook),
            Some(Role::Queen),
            Some(Role::King),
        ];
        let mut found = Vec::new();
        for origin in board.by_color(position.side_to_move()) {
            let role = board.piece_at(origin).unwrap().role();
            let wrong = if role == Role::Queen { Role::Rook } else { Role::Queen };
            for destination in Square::ALL {
                for capture in roles {
                    for promotion in roles {
                        found.push(Move::normal(origin, destination, role, capture, promotion));
                    }
                }
                found.push(Move::normal(
                    origin,
                    destination,
                    wrong,
                    board.piece_at(destination).map(Piece::role),
                    None,
                ));
                found.push(Move::en_passant(origin, destination));
                found.push(Move::castling(origin, destination));
            }
        }
        found
    }

    /// The positions legality is tested on: the wiki's six, positions along a random game from each, positions built by hand, and random setups.
    pub(super) fn legality_positions() -> Vec<Position> {
        let mut generator = Xorshift::new(0x1E6A_0000_0000_0018);
        let mut positions = Vec::new();
        for fen in WIKI_POSITIONS {
            let mut current = position(fen);
            for ply in 0..60 {
                if ply % 5 == 0 {
                    positions.push(current);
                }
                let moves = current.legal_moves();
                let Some(chosen) = moves.get(generator.below(moves.len().max(1))) else {
                    break;
                };
                current = current.play_unchecked(chosen);
            }
        }
        // Positions built by hand for what random games rarely reach: a double check (FIDE Laws, Article 3.9), en passant plain, pinned along the rank, answering a check, by a pawn pinned on the diagonal it takes along and on the other one, and by either of two pawns (Article 3.7.4.1), castling across an attacked square (Article 3.8.2.1), a promotion onto the line of a check.
        for fen in [
            "4k3/8/8/8/8/3n4/4B3/r3K2R w K - 0 1",
            "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1",
            "8/8/8/K2pP2r/8/8/8/4k3 w - d6 0 1",
            "8/8/8/3pP3/4K3/8/8/7k w - d6 0 1",
            "4k3/8/8/8/8/8/5r2/R3K2R w KQ - 0 1",
            "r3k2r/8/8/8/8/8/8/R3K2R b KQkq - 0 1",
            "8/8/8/8/1k1Pp2Q/8/8/4K3 b - d3 0 1",
            "4k3/8/8/8/2PpP3/8/8/4K3 b - c3 0 1",
            "b6k/8/8/2pP4/8/8/6K1/8 w - c6 0 1",
            "4k3/6b1/8/3pP3/8/2K5/8/8 w - d6 0 1",
            "2r1k3/1P6/K7/8/8/8/8/8 w - - 0 1",
        ] {
            positions.push(position(fen));
        }
        while positions.len() < 100 {
            if let Ok(found) = Position::from_setup(random_setup(&mut generator)) {
                positions.push(found);
            }
        }
        positions
    }

    /// Generating from one origin gives exactly the moves of the whole list that start there, no more and no fewer.
    #[test]
    fn one_origin_gives_exactly_its_moves() {
        for position in legality_positions() {
            let all = position.legal_moves();
            for origin in Square::ALL {
                let mut list = MoveList::new(position.board());
                super::generate_from(&position, origin, Bitboard::FULL, &mut list);
                let mut found: Vec<Move> = list.iter().collect();
                let mut expected: Vec<Move> = all.iter().filter(|chess_move| chess_move.origin() == origin).collect();
                found.sort_by_key(|chess_move| format!("{chess_move:?}"));
                expected.sort_by_key(|chess_move| format!("{chess_move:?}"));
                assert_eq!(found, expected, "{origin} in {}", position.fen());
            }
        }
    }

    /// `is_legal` gives the answer of the whole list for every candidate move: the same moves accepted, the same refused.
    #[test]
    fn is_legal_agrees_with_the_list_on_every_candidate() {
        let mut accepted = 0;
        for position in legality_positions() {
            let moves = position.legal_moves();
            for candidate in candidates(&position) {
                let expected = moves.contains(candidate);
                assert_eq!(
                    position.is_legal(candidate),
                    expected,
                    "{candidate:?} in {}",
                    position.fen()
                );
                accepted += usize::from(expected);
            }
        }
        assert!(accepted > 1_000, "the candidates hold legal moves: {accepted}");
    }

    /// No move is legal from a square where no piece of the side to move and of the move's role stands: an empty square, a piece of the other side, a piece of another role.
    #[test]
    fn is_legal_refuses_a_move_of_a_piece_that_is_not_there() {
        for position in legality_positions() {
            let board = position.board();
            for origin in Square::ALL {
                let own = board
                    .piece_at(origin)
                    .filter(|piece| piece.color() == position.side_to_move());
                for destination in Square::ALL {
                    let capture = board.piece_at(destination).map(Piece::role);
                    let normal = Role::ALL
                        .into_iter()
                        .flat_map(|role| [None, Some(Role::Queen)].map(|promotion| (role, promotion)))
                        .map(|(role, promotion)| Move::normal(origin, destination, role, capture, promotion));
                    let special = [
                        Move::en_passant(origin, destination),
                        Move::castling(origin, destination),
                    ];
                    for chess_move in normal.chain(special) {
                        if own.map(Piece::role) != Some(chess_move.role()) {
                            assert!(!position.is_legal(chess_move), "{chess_move:?} in {}", position.fen());
                        }
                    }
                }
            }
        }
    }

    /// Folding an iterator gives the moves `next` gives, in the same order, wherever it was stopped: at its start, inside an entry, between two promotions to one square, at its end.
    #[test]
    fn folding_gives_the_moves_next_gives() {
        let mut stops_between_promotions = 0;
        for position in legality_positions() {
            let list = position.legal_moves();
            let mut iterator = list.iter();
            let expected: Vec<Move> = std::iter::from_fn(|| iterator.next()).collect();
            for stop in 0..=expected.len() {
                let mut iterator = list.iter();
                for _ in 0..stop {
                    iterator.next();
                }
                let folded = iterator.fold(Vec::new(), |mut found, chess_move| {
                    found.push(chess_move);
                    found
                });
                assert_eq!(folded, expected[stop..], "after {stop} moves of {}", position.fen());
                stops_between_promotions += usize::from(
                    stop > 0
                        && expected.get(stop).is_some_and(|following| {
                            following.is_promotion() && following.destination() == expected[stop - 1].destination()
                        }),
                );
            }
        }
        assert!(stops_between_promotions > 10, "{stops_between_promotions}");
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

    /// The origins of each role's legal moves to each square, against the legal moves, which perft proves.
    #[test]
    fn origins_to_agree_with_the_legal_moves() {
        let mut positions = legality_positions();
        positions.extend(random_positions(0x0816_2028, 2_000, true, true));
        for position in positions {
            let moves = position.legal_moves();
            for role in [Role::Knight, Role::Bishop, Role::Rook, Role::Queen] {
                for destination in Square::ALL {
                    let expected: Bitboard = moves
                        .iter()
                        .filter(|found| found.role() == role && found.destination() == destination)
                        .map(Move::origin)
                        .collect();
                    assert_eq!(
                        position.origins_to(role, destination),
                        expected,
                        "{role:?} to {destination} at {}",
                        position.fen()
                    );
                }
            }
        }
    }

    /// A pinned piece, a single check and a double check (FIDE Laws, Articles 3.9 and 3.10), built by hand.
    #[test]
    fn origins_to_keep_pins_and_checks() {
        let pinned = position("4k3/4r3/8/8/8/1N6/4N3/4K3 w - - 0 1");
        assert_eq!(pinned.origins_to(Role::Knight, Square::D4), Bitboard::from(Square::B3));
        let checked = position("4k3/8/8/8/8/1N6/8/r3K3 w - - 0 1");
        assert_eq!(
            checked.origins_to(Role::Knight, Square::C1),
            Bitboard::from(Square::B3),
            "a block"
        );
        assert_eq!(
            checked.origins_to(Role::Knight, Square::A1),
            Bitboard::from(Square::B3),
            "a capture of the checker"
        );
        assert_eq!(
            checked.origins_to(Role::Knight, Square::D2),
            Bitboard::EMPTY,
            "no answer to the check"
        );
        let double = position("4k3/8/8/8/8/1N3n2/8/r3K3 w - - 0 1");
        assert_eq!(double.origins_to(Role::Knight, Square::A1), Bitboard::EMPTY);
        assert_eq!(
            position("4k3/8/8/8/8/8/8/4K3 w - - 0 1").origins_to(Role::King, Square::E2),
            Bitboard::EMPTY
        );
    }

    /// Every pawn move judged alone, against the legal moves, which perft proves: from each square to each square, with no promotion and each of the four, on the legality positions, on random positions with castling rights and en passant squares, and on a double check a pawn could answer half of; en passant captures aside.
    #[test]
    fn pawn_moves_to_agree_with_the_legal_moves() {
        let mut positions = legality_positions();
        positions.extend(random_positions(0x5A17_9E3D, 1_000, true, true));
        // A double check by a knight and a bishop, uncovered as the knight went from b4 to d3: the pawn on c2 reaches the knight and the square between the bishop and the king, and may do neither (FIDE Laws, Article 3.9).
        positions.push(position("6k1/8/8/b7/8/3n4/2P5/4K3 w - - 0 1"));
        let mut found = 0;
        for position in positions {
            let moves: Vec<Move> = position
                .legal_moves()
                .iter()
                .filter(|candidate| candidate.role() == Role::Pawn && !candidate.is_en_passant())
                .collect();
            for origin in Square::ALL {
                for destination in Square::ALL {
                    for promotion in [
                        None,
                        Some(Role::Queen),
                        Some(Role::Rook),
                        Some(Role::Bishop),
                        Some(Role::Knight),
                    ] {
                        let expected = moves.iter().copied().find(|candidate| {
                            candidate.origin() == origin
                                && candidate.destination() == destination
                                && candidate.promotion() == promotion
                        });
                        found += usize::from(expected.is_some());
                        assert_eq!(
                            position.pawn_move_to(origin, destination, promotion),
                            expected,
                            "{origin}{destination} {promotion:?} at {}",
                            position.fen()
                        );
                    }
                }
            }
        }
        assert!(found > 1_000, "{found} pawn moves");
    }
}
