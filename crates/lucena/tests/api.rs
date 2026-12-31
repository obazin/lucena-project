//! The traits every program may rely on, checked at compile time: a change that loses one, a breaking change of the API, fails the build.

use lucena::{
    Bitboard, Board, CastlingRights, CastlingSide, Color, Epd, EpdSyntaxError, FenError, FenSyntaxError, File,
    IllegalMoveError, IllegalUciError, Material, Move, MoveList, Moves, Operation, Outcome, Piece, PieceMoves,
    PieceMovesIterator, Position, PositionError, Rank, Role, San, SanError, SanSyntaxError, Setup, Square,
    SquareSyntaxError, Squares, Suffix, Uci, UciSyntaxError, Zobrist,
};

/// Compiles only for a type that threads can share and send, and that can be moved once pinned.
const fn is_send_sync_and_unpin<T: Send + Sync + Unpin>() {}

/// As [`is_send_sync_and_unpin`], for a value whose type has no name.
const fn value_is_send_sync_and_unpin<T: Send + Sync + Unpin>(_value: &T) {}

/// Compiles only for a type copied by assignment.
const fn is_copy<T: Copy>() {}

#[test]
fn every_public_type_is_send_sync_and_unpin() {
    is_send_sync_and_unpin::<Bitboard>();
    is_send_sync_and_unpin::<Board>();
    is_send_sync_and_unpin::<CastlingRights>();
    is_send_sync_and_unpin::<CastlingSide>();
    is_send_sync_and_unpin::<Color>();
    is_send_sync_and_unpin::<Epd>();
    is_send_sync_and_unpin::<EpdSyntaxError>();
    is_send_sync_and_unpin::<FenError>();
    is_send_sync_and_unpin::<FenSyntaxError>();
    is_send_sync_and_unpin::<File>();
    is_send_sync_and_unpin::<IllegalMoveError>();
    is_send_sync_and_unpin::<IllegalUciError>();
    is_send_sync_and_unpin::<Material>();
    is_send_sync_and_unpin::<Move>();
    is_send_sync_and_unpin::<MoveList>();
    is_send_sync_and_unpin::<Moves<'_>>();
    is_send_sync_and_unpin::<Operation>();
    is_send_sync_and_unpin::<Outcome>();
    is_send_sync_and_unpin::<Piece>();
    is_send_sync_and_unpin::<PieceMoves<'_>>();
    is_send_sync_and_unpin::<PieceMovesIterator<'_>>();
    is_send_sync_and_unpin::<Position>();
    is_send_sync_and_unpin::<PositionError>();
    is_send_sync_and_unpin::<Rank>();
    is_send_sync_and_unpin::<Role>();
    is_send_sync_and_unpin::<San>();
    is_send_sync_and_unpin::<SanError>();
    is_send_sync_and_unpin::<SanSyntaxError>();
    is_send_sync_and_unpin::<Setup>();
    is_send_sync_and_unpin::<Square>();
    is_send_sync_and_unpin::<SquareSyntaxError>();
    is_send_sync_and_unpin::<Squares>();
    is_send_sync_and_unpin::<Suffix>();
    is_send_sync_and_unpin::<Uci>();
    is_send_sync_and_unpin::<UciSyntaxError>();
    is_send_sync_and_unpin::<Zobrist>();
}

#[test]
fn the_writers_of_fen_and_epd_are_send_sync_and_unpin() {
    let position = Position::starting();
    value_is_send_sync_and_unpin(&position.fen());
    value_is_send_sync_and_unpin(&position.fen_with_legal_en_passant());
    value_is_send_sync_and_unpin(&position.epd());
    value_is_send_sync_and_unpin(&position.epd_with_legal_en_passant());
    value_is_send_sync_and_unpin(&position.into_setup().fen());
    value_is_send_sync_and_unpin(&position.into_setup().epd());
}

#[test]
fn every_type_but_the_epd_records_the_move_list_and_the_iterators_is_copy() {
    is_copy::<Bitboard>();
    is_copy::<Board>();
    is_copy::<CastlingRights>();
    is_copy::<CastlingSide>();
    is_copy::<Color>();
    is_copy::<EpdSyntaxError>();
    is_copy::<FenError>();
    is_copy::<FenSyntaxError>();
    is_copy::<File>();
    is_copy::<IllegalMoveError>();
    is_copy::<IllegalUciError>();
    is_copy::<Material>();
    is_copy::<Move>();
    is_copy::<Outcome>();
    is_copy::<Piece>();
    is_copy::<PieceMoves<'_>>();
    is_copy::<Position>();
    is_copy::<PositionError>();
    is_copy::<Rank>();
    is_copy::<Role>();
    is_copy::<San>();
    is_copy::<SanError>();
    is_copy::<SanSyntaxError>();
    is_copy::<Setup>();
    is_copy::<Square>();
    is_copy::<SquareSyntaxError>();
    is_copy::<Suffix>();
    is_copy::<Uci>();
    is_copy::<UciSyntaxError>();
    is_copy::<Zobrist>();
}
