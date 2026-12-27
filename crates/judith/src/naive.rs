//! Naive answers to the questions the tables and bitboards answer fast, for the tests to compare against: the board read square by square, the moves of the FIDE Laws of Chess walked step by step, no table.

use crate::{Board, CastlingRights, CastlingSide, Color, Piece, Role, Setup, Square};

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

/// A move as the naive generator finds it: origin, destination, the role that moves, the role captured, the promotion, and whether it is en passant and castling.
pub(crate) type MoveTuple = (Square, Square, Role, Option<Role>, Option<Role>, bool, bool);

/// The legal moves of `setup`, found without tables: each piece of the side to move walked to every square its moves reach (FIDE Laws, Article 3), each move played on a copy of the board, and kept when no piece then attacks the mover's king. Sorted.
pub(crate) fn legal_moves(setup: &Setup) -> Vec<MoveTuple> {
    let board = setup.board();
    let mover = setup.side_to_move();
    let forward: i8 = if mover == Color::White { 1 } else { -1 };
    let starting_rank = if mover == Color::White { 1 } else { 6 };
    let mut candidates: Vec<(MoveTuple, Board)> = Vec::new();
    for origin in Square::ALL {
        let Some(piece) = board.piece_at(origin) else { continue };
        if piece.color() != mover {
            continue;
        }
        for destination in Square::ALL {
            let target = board.piece_at(destination);
            if target.is_some_and(|target| target.color() == mover) {
                continue;
            }
            let reaches = if piece.role() == Role::Pawn {
                let file_delta = i32::from(destination.file().index()) - i32::from(origin.file().index());
                let rank_delta = i32::from(destination.rank().index()) - i32::from(origin.rank().index());
                let one = origin.offset(0, forward);
                let advance = file_delta == 0 && rank_delta == i32::from(forward) && target.is_none();
                let double = file_delta == 0
                    && rank_delta == 2 * i32::from(forward)
                    && origin.rank().index() == starting_rank
                    && target.is_none()
                    && one.is_some_and(|one| board.piece_at(one).is_none());
                let capture = attacks(&board, piece, origin, destination)
                    && (target.is_some() || setup.en_passant_square() == Some(destination));
                advance || double || capture
            } else {
                attacks(&board, piece, origin, destination)
            };
            if !reaches {
                continue;
            }
            let promotes = piece.role() == Role::Pawn && matches!(destination.rank().index(), 0 | 7);
            let promotions: &[Option<Role>] = if promotes {
                &[
                    Some(Role::Queen),
                    Some(Role::Rook),
                    Some(Role::Bishop),
                    Some(Role::Knight),
                ]
            } else {
                &[None]
            };
            for &promotion in promotions {
                let mut after = board;
                after.remove_piece(origin);
                let en_passant = piece.role() == Role::Pawn && target.is_none() && origin.file() != destination.file();
                if en_passant {
                    after.remove_piece(Square::new(destination.file(), origin.rank()));
                }
                after.set_piece(destination, Piece::new(mover, promotion.unwrap_or(piece.role())));
                let capture = if en_passant {
                    Some(Role::Pawn)
                } else {
                    target.map(Piece::role)
                };
                let tuple = (origin, destination, piece.role(), capture, promotion, en_passant, false);
                candidates.push((tuple, after));
            }
        }
    }
    candidates.extend(castlings(setup));
    let mut legal: Vec<MoveTuple> = candidates
        .into_iter()
        .filter(|(_, after)| {
            let king = Square::ALL
                .into_iter()
                .find(|&square| after.piece_at(square) == Some(Piece::new(mover, Role::King)));
            king.is_some_and(|king| attackers(after, king, !mover).is_empty())
        })
        .map(|(tuple, _)| tuple)
        .collect();
    legal.sort();
    legal
}

/// The castlings of `setup`, each with the board after it, read from FIDE Laws Article 3.8.2 square by square: the right held, king and rook on their starting squares, every square between them empty, the king not in check and the square it crosses not attacked. Whether the square it reaches is attacked is left to the check after the move, as for every other move.
fn castlings(setup: &Setup) -> Vec<(MoveTuple, Board)> {
    let board = setup.board();
    let mover = setup.side_to_move();
    let rank = if mover == Color::White { 0 } else { 7 };
    let at = |file: u8| Square::from_index(rank * 8 + file).unwrap_or(Square::A1);
    let king = at(4);
    let mut found = Vec::new();
    for (side, rook_file, crossed_file, destination_file, rook_destination_file) in
        [(CastlingSide::King, 7, 5, 6, 5), (CastlingSide::Queen, 0, 3, 2, 3)]
    {
        let rook = at(rook_file);
        let in_place = board.piece_at(king) == Some(Piece::new(mover, Role::King))
            && board.piece_at(rook) == Some(Piece::new(mover, Role::Rook));
        let (low, high) = (rook_file.min(4), rook_file.max(4));
        let empty_between = (low + 1..high).all(|file| board.piece_at(at(file)).is_none());
        let safe = |square: Square| attackers(&board, square, !mover).is_empty();
        if setup.castling_rights().contains(mover, side)
            && in_place
            && empty_between
            && safe(king)
            && safe(at(crossed_file))
        {
            let mut after = board;
            after.remove_piece(king);
            after.remove_piece(rook);
            after.set_piece(at(destination_file), Piece::new(mover, Role::King));
            after.set_piece(at(rook_destination_file), Piece::new(mover, Role::Rook));
            found.push(((king, at(destination_file), Role::King, None, None, false, true), after));
        }
    }
    found
}

/// The setup after the move from `origin` to `destination`, promoting to `promotion`, worked out square by square from the FIDE Laws and the FEN fields of the PGN standard, section 16.1: the piece moves; a pawn moving diagonally to an empty square takes the pawn beside it (Article 3.7.4.1); a king moving two files brings the rook of that corner next to it on the other side (Article 3.8.2); each castling right is kept only while its king and rook still stand on their starting squares (Article 3.8.2.1); the en passant square is the one a pawn passed over moving two ranks; the halfmove clock goes back to 0 after a pawn move or a capture (Article 9.3); the fullmove number counts up after Black's move.
pub(crate) fn play(setup: &Setup, origin: Square, destination: Square, promotion: Option<Role>) -> Setup {
    let mut board = setup.board();
    let mover = setup.side_to_move();
    let Some(piece) = board.remove_piece(origin) else {
        return *setup;
    };
    let file_delta = i32::from(destination.file().index()) - i32::from(origin.file().index());
    let rank_delta = i32::from(destination.rank().index()) - i32::from(origin.rank().index());
    let mut captured = board.remove_piece(destination).is_some();
    if piece.role() == Role::Pawn && file_delta != 0 && !captured {
        captured = board
            .remove_piece(Square::new(destination.file(), origin.rank()))
            .is_some();
    }
    if piece.role() == Role::King && file_delta.abs() == 2 {
        let (corner, beside) = if file_delta > 0 { (7, -1) } else { (0, 1) };
        let rank = origin.rank().index();
        let rook = board.remove_piece(Square::from_index(rank * 8 + corner).unwrap_or(origin));
        if let (Some(rook), Some(square)) = (rook, destination.offset(beside, 0)) {
            board.set_piece(square, rook);
        }
    }
    board.set_piece(destination, Piece::new(mover, promotion.unwrap_or(piece.role())));
    let mut next = *setup;
    next.set_board(board);
    next.set_side_to_move(!mover);
    let mut rights = CastlingRights::NONE;
    for (color, side, king, rook) in [
        (Color::White, CastlingSide::King, Square::E1, Square::H1),
        (Color::White, CastlingSide::Queen, Square::E1, Square::A1),
        (Color::Black, CastlingSide::King, Square::E8, Square::H8),
        (Color::Black, CastlingSide::Queen, Square::E8, Square::A8),
    ] {
        let in_place = board.piece_at(king) == Some(Piece::new(color, Role::King))
            && board.piece_at(rook) == Some(Piece::new(color, Role::Rook));
        if setup.castling_rights().contains(color, side) && in_place {
            rights.insert(color, side);
        }
    }
    next.set_castling_rights(rights);
    let passed = (piece.role() == Role::Pawn && rank_delta.abs() == 2)
        .then(|| origin.offset(0, if rank_delta > 0 { 1 } else { -1 }))
        .flatten();
    let _ = next.set_en_passant_square(passed);
    let resets = piece.role() == Role::Pawn || captured;
    next.set_halfmove_clock(if resets {
        0
    } else {
        setup.halfmove_clock().saturating_add(1)
    });
    if mover == Color::Black {
        next.set_fullmove_number(setup.fullmove_number().saturating_add(1));
    }
    next
}
