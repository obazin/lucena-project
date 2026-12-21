//! Naive answers to the questions the tables and bitboards answer fast, for the tests to compare against: the board read square by square, the moves of the FIDE Laws of Chess walked step by step, no table.

use crate::{Board, Color, Piece, Role, Square};

/// Whether a `piece` on `from` attacks `target`, by geometry alone: the moves of FIDE Laws Article 3, the board read square by square, no table.
pub(crate) fn attacks(board: &Board, piece: Piece, from: Square, target: Square) -> bool {
    let file_delta = i32::from(target.file().index()) - i32::from(from.file().index());
    let rank_delta = i32::from(target.rank().index()) - i32::from(from.rank().index());
    let forward = if piece.color() == Color::White { 1 } else { -1 };
    let slides = |diagonal: bool| {
        let aligned = if diagonal {
            file_delta.abs() == rank_delta.abs()
        } else {
            file_delta == 0 || rank_delta == 0
        };
        if !aligned || from == target {
            return false;
        }
        let step = (
            i8::try_from(file_delta.signum()).unwrap_or(0),
            i8::try_from(rank_delta.signum()).unwrap_or(0),
        );
        let mut square = from;
        while let Some(next) = square.offset(step.0, step.1) {
            if next == target {
                return true;
            }
            if board.piece_at(next).is_some() {
                return false;
            }
            square = next;
        }
        false
    };
    match piece.role() {
        Role::Pawn => rank_delta == forward && file_delta.abs() == 1,
        Role::Knight => file_delta.abs() * rank_delta.abs() == 2,
        Role::Bishop => slides(true),
        Role::Rook => slides(false),
        Role::Queen => slides(true) || slides(false),
        Role::King => file_delta.abs().max(rank_delta.abs()) == 1,
    }
}

/// The squares of the pieces of `color` that attack `target`, in ascending order.
pub(crate) fn attackers(board: &Board, target: Square, color: Color) -> Vec<Square> {
    Square::ALL
        .into_iter()
        .filter(|&from| {
            board
                .piece_at(from)
                .is_some_and(|piece| piece.color() == color && attacks(board, piece, from, target))
        })
        .collect()
}
