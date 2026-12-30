//! Converting a SAN to the legal move it names without listing the position's moves: [`San::to_move`] and [`San::to_move_lenient`].

use super::{Movement, San, SanError};
use crate::{Bitboard, CastlingSide, Color, File, Move, Piece, Position, Rank, Role, Square};

/// Whether converting a SAN checks its `x` against the move.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum CaptureMarker {
    Checked,
    Ignored,
}

/// The square a pawn of the side to move writes from to `destination`: on `origin_file` one rank behind for a capture; for an advance one rank behind, or two when that square is empty and the destination is on the rank of the advance of two squares.
fn pawn_origin(position: &Position, origin_file: Option<File>, destination: Square) -> Option<Square> {
    let (backward, double_rank) = match position.side_to_move() {
        Color::White => (-1, Rank::Fourth),
        Color::Black => (1, Rank::Fifth),
    };
    if let Some(file) = origin_file {
        return Square::new(file, destination.rank()).offset(0, backward);
    }
    let behind = destination.offset(0, backward)?;
    if destination.rank() == double_rank && position.board_reference().piece_at(behind).is_none() {
        behind.offset(0, backward)
    } else {
        Some(behind)
    }
}

impl San {
    /// The legal move named, the capture marker checked or not.
    pub(super) fn find_move(self, position: &Position, marker: CaptureMarker) -> Result<Move, SanError> {
        let king = position
            .board_reference()
            .by_piece(Piece::new(position.side_to_move(), Role::King))
            .first()
            .ok_or(SanError::Illegal)?;
        match self.movement {
            Movement::Castling(side) => find_castling(position, king, side),
            Movement::Piece {
                role,
                origin_file,
                origin_rank,
                capture,
                destination,
                promotion,
            } => {
                let origins = candidate_origins(position, king, role, origin_file, origin_rank, destination);
                // Every piece going to the destination captures there or none does, so a wrong x matches none of them, however many there are.
                if marker == CaptureMarker::Checked
                    && role != Role::Pawn
                    && position.board_reference().role_at(destination).is_some() != capture
                {
                    return Err(SanError::Illegal);
                }
                let origin = origins.first().ok_or(SanError::Illegal)?;
                if origins.count() > 1 {
                    return Err(SanError::Ambiguous);
                }
                let found = found_move(position, role, origin, destination, promotion).ok_or(SanError::Illegal)?;
                if marker == CaptureMarker::Checked && found.is_capture() != capture {
                    return Err(SanError::Illegal);
                }
                Ok(found)
            }
        }
    }
}

/// The castling of the side to move towards `side`, when it is legal: the king's move of two squares among the moves of its square.
fn find_castling(position: &Position, king: Square, side: CastlingSide) -> Result<Move, SanError> {
    let destination = king
        .offset(if side == CastlingSide::King { 2 } else { -2 }, 0)
        .ok_or(SanError::Illegal)?;
    position
        .moves_from(king)
        .find(king, destination, None)
        .filter(|found| found.is_castling())
        .ok_or(SanError::Illegal)
}

/// The squares a piece of `role` may go to `destination` from, narrowed to the file and the rank written: a pawn's one square, the king's, or the origins of the legal moves of a knight, bishop, rook or queen.
fn candidate_origins(
    position: &Position,
    king: Square,
    role: Role,
    origin_file: Option<File>,
    origin_rank: Option<Rank>,
    destination: Square,
) -> Bitboard {
    let mut origins = match role {
        Role::Pawn => pawn_origin(position, origin_file, destination).map_or(Bitboard::EMPTY, Bitboard::from),
        Role::King => Bitboard::from(king),
        _ => position.origins_to(role, destination),
    };
    if let Some(file) = origin_file {
        origins &= Bitboard::from_file(file);
    }
    if let Some(rank) = origin_rank {
        origins &= Bitboard::from_rank(rank);
    }
    origins
}

/// The legal move from the one candidate `origin`: a pawn's judged alone, or among the moves of its square for an en passant capture; the king's among the moves of its square, castling aside; a piece's built directly, since its origins are those of its legal moves to the destination.
fn found_move(
    position: &Position,
    role: Role,
    origin: Square,
    destination: Square,
    promotion: Option<Role>,
) -> Option<Move> {
    match role {
        Role::Pawn if position.en_passant_square() != Some(destination) => {
            position.pawn_move_to(origin, destination, promotion)
        }
        Role::Pawn | Role::King => position
            .moves_from(origin)
            .find(origin, destination, promotion)
            .filter(|found| found.role() == role && !found.is_castling()),
        _ => Some(Move::normal(
            origin,
            destination,
            role,
            position.board_reference().role_at(destination),
            None,
        )),
    }
}
