//! A move judged by itself, under the same check and pin masks as the generation, and with no other move generated.

use super::{Masks, castling_destinations, legal_en_passant_origins, one_pawn_reach};
use crate::attacks::{attackers_through, between, bishop_rays, king_attacks, knight_attacks, rook_rays};
use crate::moves::PROMOTIONS;
use crate::{Bitboard, Board, Color, Move, Piece, Position, Rank, Role, Square};

impl Position {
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

    /// The legal move of the pawn of the side to move on `origin` to `destination`, promoting to `promotion`, en passant aside: the same move [`Position::legal_moves`] gives, found without generating a move. `None` when there is none: no pawn of the side to move on `origin`, a destination it cannot reach or that leaves its king in check, a promotion missing on the last rank or given elsewhere, and any en passant capture, which [`Position::legal_moves_from`] judges.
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
