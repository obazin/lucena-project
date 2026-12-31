//! The legal moves of the piece on one square, without the others (decision 0024) and without a list.

use super::{Masks, castling_destinations, king_destinations, legal_en_passant_origins, one_pawn_reach};
use crate::attacks::{bishop_attacks, knight_attacks, pawn_attacks, queen_attacks, rook_attacks};
use crate::{Bitboard, PieceMoves, Position, Role, Square};

impl Position {
    /// The legal moves of the piece on `origin`, in an unspecified order: exactly those of [`Position::legal_moves`] whose [`Move::origin`](crate::Move::origin) is that square, generated without the others and without a list.
    ///
    /// A square that has no piece of the side to move gives no move, and is no error. The answer borrows the position; [`Position::legal_moves_within`] gives the same moves as a [`MoveList`](crate::MoveList), which stands alone, and takes several origins and chosen destinations.
    ///
    /// ```
    /// use lucena::{Position, Square};
    ///
    /// let start = Position::starting();
    /// let knight = start.legal_moves_from(Square::G1);
    /// assert_eq!(knight.len(), 2);
    /// assert!(knight.destinations().contains(Square::F3));
    /// for chess_move in knight {
    ///     assert_eq!(chess_move.origin(), Square::G1);
    /// }
    /// assert!(start.legal_moves_from(Square::E4).is_empty());
    /// ```
    #[must_use]
    pub fn legal_moves_from(&self, origin: Square) -> PieceMoves<'_> {
        piece_moves(self, origin, Bitboard::FULL)
    }
}

/// The legal moves of the piece of the side to move on `origin` to a square of `destinations`, the same as those [`generate`](super::generate) gives from that square alone, with fewer instructions: none when the square holds no piece of the side to move.
pub(super) fn piece_moves(position: &Position, origin: Square, destinations: Bitboard) -> PieceMoves<'_> {
    let board = position.board_reference();
    let mover = position.side_to_move();
    let none = PieceMoves::new(board, origin, Role::Pawn, Bitboard::EMPTY);
    let Some(piece) = board.piece_at(origin).filter(|piece| piece.color() == mover) else {
        return none;
    };
    let role = piece.role();
    if role == Role::King {
        let mut reach = king_destinations(board, origin, mover, destinations);
        if position.checkers().is_empty() {
            reach |= castling_destinations(position, board, origin, mover, destinations);
        }
        return PieceMoves::new(board, origin, role, reach);
    }
    let Some(masks) = Masks::of(position) else {
        return none;
    };
    // Under a double check only the king moves.
    if masks.checkers.count() > 1 {
        return none;
    }
    let allowed = masks.allowed(origin) & destinations;
    let reach = match role {
        Role::Pawn => {
            let mut reach = one_pawn_reach(board, mover, origin) & allowed;
            // Only a pawn beside the passed pawn can take it: the board is copied to judge the capture only then.
            if let Some(destination) = position.en_passant_square()
                && (pawn_attacks(mover, origin) & destinations).contains(destination)
                && legal_en_passant_origins(position, board, masks.king, mover, Bitboard::FULL).contains(origin)
            {
                reach.insert(destination);
            }
            reach
        }
        // A pinned knight keeps no move: its attacks never lie on its pin line.
        Role::Knight => knight_attacks(origin) & allowed,
        Role::Bishop => bishop_attacks(origin, masks.occupied) & allowed,
        Role::Rook => rook_attacks(origin, masks.occupied) & allowed,
        _ => queen_attacks(origin, masks.occupied) & allowed,
    };
    PieceMoves::new(board, origin, role, reach)
}

#[cfg(test)]
mod tests {
    use crate::generation::tests::{
        candidates, legality_positions, move_tuple, positions_with_an_en_passant_square, random_positions,
    };
    use crate::naive::{self, MoveTuple};
    use crate::{Bitboard, Move, PieceMoves, Position, Role, Square};

    /// The moves as naive tuples, sorted.
    fn tuples(moves: PieceMoves<'_>) -> Vec<MoveTuple> {
        let mut found: Vec<MoveTuple> = moves.iter().map(move_tuple).collect();
        found.sort();
        found
    }

    /// The destinations from `origin` in `fen`, in the order of the squares.
    fn destinations(fen: &str, origin: Square) -> Vec<Square> {
        let position = Position::from_fen(fen).expect(fen);
        position.legal_moves_from(origin).destinations().into_iter().collect()
    }

    /// From every square, the moves, their destinations and their number are those of the naive moves that start there.
    #[test]
    fn the_moves_from_a_square_are_the_naive_ones() {
        let mut positions = legality_positions();
        positions.extend(random_positions(0x9A27_0000_0000_0061, 400, true, true));
        positions.extend(positions_with_an_en_passant_square());
        let (mut given, mut promotions, mut castlings, mut en_passant) = (0, 0, 0, 0);
        for position in positions {
            let naive = naive::legal_moves(&position.into_setup());
            for origin in Square::ALL {
                let expected: Vec<MoveTuple> = naive.iter().copied().filter(|tuple| tuple.0 == origin).collect();
                let moves = position.legal_moves_from(origin);
                let context = format!("{origin} in {}", position.fen());
                assert_eq!(tuples(moves), expected, "{context}");
                let mut by_for_each = Vec::new();
                moves.iter().for_each(|found| by_for_each.push(move_tuple(found)));
                by_for_each.sort();
                assert_eq!(by_for_each, expected, "by for_each, {context}");
                assert_eq!(moves.origin(), origin, "{context}");
                assert_eq!(moves.len(), expected.len(), "{context}");
                assert_eq!(moves.is_empty(), expected.is_empty(), "{context}");
                let expected_destinations: Bitboard = expected.iter().map(|tuple| tuple.1).collect();
                assert_eq!(moves.destinations(), expected_destinations, "{context}");
                given += expected.len();
                promotions += expected.iter().filter(|tuple| tuple.4.is_some()).count();
                en_passant += expected.iter().filter(|tuple| tuple.5).count();
                castlings += expected.iter().filter(|tuple| tuple.6).count();
            }
        }
        assert!(
            given > 10_000 && promotions > 100 && castlings > 10 && en_passant >= 50,
            "{given} moves, {promotions} promotions, {castlings} castlings, {en_passant} en passant"
        );
    }

    /// Among every move of the forms a move can take, those of a square are the naive ones, and no other square has them.
    #[test]
    fn a_square_contains_its_naive_moves_and_no_other() {
        let mut accepted = 0;
        for position in legality_positions() {
            let naive = naive::legal_moves(&position.into_setup());
            for candidate in candidates(&position) {
                let expected = naive.binary_search(&move_tuple(candidate)).is_ok();
                assert_eq!(
                    position.legal_moves_from(candidate.origin()).contains(candidate),
                    expected,
                    "{candidate:?} in {}",
                    position.fen()
                );
                let elsewhere = position.legal_moves_from(candidate.destination());
                assert!(!elsewhere.contains(candidate), "{candidate:?} in {}", position.fen());
                accepted += usize::from(expected);
            }
        }
        assert!(accepted > 1_000, "the candidates hold legal moves: {accepted}");
    }

    /// An empty square and a piece of the other side have no move.
    #[test]
    fn a_square_without_a_piece_to_move_gives_no_move() {
        let start = Position::starting();
        for origin in [Square::E4, Square::G8, Square::E7] {
            assert!(start.legal_moves_from(origin).is_empty(), "{origin}");
            assert_eq!(start.legal_moves_from(origin).iter().next(), None, "{origin}");
        }
        assert!(start.legal_moves_from(Square::A1).is_empty(), "a rook without a move");
        assert_eq!(start.legal_moves_from(Square::E2).len(), 2);
    }

    /// Pins and checks hold for one piece as for all (FIDE Laws, Articles 3.9 and 3.10).
    #[test]
    fn a_piece_keeps_pins_and_checks() {
        let pinned = "4r1k1/8/8/8/8/8/4R3/4K3 w - - 0 1";
        assert_eq!(
            destinations(pinned, Square::E2),
            [Square::E3, Square::E4, Square::E5, Square::E6, Square::E7, Square::E8],
            "along its pin"
        );
        let single_check = "4k3/8/8/8/8/2B5/2NP4/r3K3 w - - 0 1";
        assert_eq!(destinations(single_check, Square::C3), [Square::A1]);
        assert_eq!(
            destinations(single_check, Square::D2),
            [],
            "it does not answer the check"
        );
        assert_eq!(destinations(single_check, Square::E1), [Square::E2, Square::F2]);
        let double_check = "4k3/8/8/8/8/2B2n2/8/r3K3 w - - 0 1";
        assert_eq!(destinations(double_check, Square::C3), [], "only the king moves");
        assert_eq!(destinations(double_check, Square::E1), [Square::E2, Square::F2]);
    }

    /// Castling is at the king's square and its destination (FIDE Laws, Article 3.8.2), and not under a check or across an attacked square (Article 3.8.2.1).
    #[test]
    fn castling_is_a_destination_of_the_king() {
        let both = Position::from_fen("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1").unwrap();
        let king = both.legal_moves_from(Square::E1);
        for destination in [Square::C1, Square::G1] {
            assert!(king.contains(Move::castling(Square::E1, destination)), "{destination}");
        }
        assert_eq!(king.iter().filter(|found| found.is_castling()).count(), 2);
        assert!(
            both.legal_moves_from(Square::H1)
                .iter()
                .all(|found| !found.is_castling())
        );
        let across_an_attack = "4k3/8/8/8/8/8/5r2/R3K2R w KQ - 0 1";
        assert!(!destinations(across_an_attack, Square::E1).contains(&Square::G1));
        let under_check = "4k3/8/8/8/8/8/4r3/R3K2R w KQ - 0 1";
        assert_eq!(
            destinations(under_check, Square::E1),
            [Square::D1, Square::F1, Square::E2]
        );
    }

    /// Each destination on the last rank gives its four moves (FIDE Laws, Article 3.7.5.1), for either side.
    #[test]
    fn a_promotion_gives_its_four_moves() {
        for (fen, origin, reached) in [
            (
                "r1n1k3/1P6/8/8/8/8/8/4K3 w - - 0 1",
                Square::B7,
                [Square::A8, Square::B8, Square::C8],
            ),
            (
                "4k3/8/8/8/8/8/1p6/R1N1K3 b - - 0 1",
                Square::B2,
                [Square::A1, Square::B1, Square::C1],
            ),
        ] {
            let position = Position::from_fen(fen).expect(fen);
            let pawn = position.legal_moves_from(origin);
            assert_eq!(pawn.destinations().into_iter().collect::<Vec<_>>(), reached);
            assert_eq!(pawn.len(), 12);
            for (destination, capture) in reached.into_iter().zip([Some(Role::Rook), None, Some(Role::Knight)]) {
                for role in [Role::Queen, Role::Rook, Role::Bishop, Role::Knight] {
                    let promotion = Move::normal(origin, destination, Role::Pawn, capture, Some(role));
                    assert!(pawn.contains(promotion), "{promotion:?} in {fen}");
                }
            }
        }
        let in_the_middle = Position::from_fen("4k3/8/8/8/8/8/1P6/4K3 w - - 0 1").unwrap();
        assert_eq!(in_the_middle.legal_moves_from(Square::B2).len(), 2, "no promotion");
    }

    /// En passant ends on the empty square the pawn passes over (FIDE Laws, Article 3.7.4.1), only when it leaves the king safe (Article 3.9).
    #[test]
    fn en_passant_is_a_destination_when_it_is_legal() {
        for (fen, origin, expected, reason) in [
            (
                "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1",
                Square::E5,
                vec![Square::D6, Square::E6],
                "plain",
            ),
            (
                "8/8/8/K2pP2r/8/8/8/4k3 w - d6 0 1",
                Square::E5,
                vec![Square::E6],
                "it would uncover the king along the rank",
            ),
            (
                "8/8/8/3pP3/4K3/8/8/7k w - d6 0 1",
                Square::E5,
                vec![Square::D6],
                "it takes the pawn that gives check",
            ),
            (
                "b6k/8/8/2pP4/8/8/6K1/8 w - c6 0 1",
                Square::D5,
                vec![Square::C6],
                "the pawn stays between the bishop and its king",
            ),
        ] {
            assert_eq!(destinations(fen, origin), expected, "{reason}");
            let position = Position::from_fen(fen).expect(fen);
            let taking: Vec<Move> = position
                .legal_moves_from(origin)
                .iter()
                .filter(|found| found.is_en_passant())
                .collect();
            let square = position.en_passant_square().expect(fen);
            let is_legal = expected.contains(&square);
            assert_eq!(
                taking,
                vec![Move::en_passant(origin, square); usize::from(is_legal)],
                "{reason}"
            );
        }
        let knight_to_the_square = Position::from_fen("4k3/8/8/3pP3/2N5/8/8/4K3 w - d6 0 1").unwrap();
        let knight = knight_to_the_square.legal_moves_from(Square::C4);
        assert!(knight.contains(Move::normal(Square::C4, Square::D6, Role::Knight, None, None)));
    }
}
