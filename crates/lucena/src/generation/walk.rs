//! The legal moves given one by one to a function, without a list (decision 0024).

use super::generate;
use crate::moves::MoveGiver;
use crate::{Bitboard, Move, Position};
use core::ops::ControlFlow;

impl Position {
    /// Gives each legal move to `each`, in an unspecified order, until it answers [`ControlFlow::Break`]: exactly the moves of [`Position::legal_moves`], each once, and no list is made of them.
    ///
    /// It returns the first `Break`, after which `each` is not called again, or [`ControlFlow::Continue`] once every move is given. The generation may still look at the pieces that are left after a `Break`; [`Position::has_legal_move`] answers whether there is a move at all, and [`Position::legal_moves`] gives a list to count, to search and to keep.
    ///
    /// ```
    /// use core::ops::ControlFlow;
    /// use lucena::{Move, Position};
    ///
    /// let position = Position::from_fen("4k3/8/8/3p4/4P3/8/8/4K3 w - - 0 1")?;
    /// let mut quiet_moves = 0;
    /// let first_capture = position.try_for_each_legal_move(|chess_move| {
    ///     if chess_move.is_capture() {
    ///         return ControlFlow::Break(chess_move);
    ///     }
    ///     quiet_moves += 1;
    ///     ControlFlow::Continue(())
    /// });
    /// assert_eq!(first_capture.break_value().map(Move::origin), Some(lucena::Square::E4));
    /// assert!(quiet_moves <= 6);
    /// # Ok::<(), lucena::FenError>(())
    /// ```
    #[inline]
    pub fn try_for_each_legal_move<Break>(&self, each: impl FnMut(Move) -> ControlFlow<Break>) -> ControlFlow<Break> {
        let mut giver = MoveGiver::new(self.board_reference(), each);
        generate(self, Bitboard::FULL, Bitboard::FULL, &mut giver);
        giver.answer()
    }
}

#[cfg(test)]
mod tests {
    use crate::generation::tests::{
        legality_positions, move_tuple, positions_with_an_en_passant_square, random_positions,
    };
    use crate::naive::{self, MoveTuple};
    use crate::{Move, Position, Role, Square};
    use core::ops::ControlFlow;

    /// The moves given up to `count` of them, the last answered with a `Break`, and what is returned.
    fn given(position: &Position, count: usize) -> (Vec<Move>, ControlFlow<usize>) {
        let mut found = Vec::new();
        let answer = position.try_for_each_legal_move(|chess_move| {
            found.push(chess_move);
            if found.len() == count {
                ControlFlow::Break(count)
            } else {
                ControlFlow::Continue(())
            }
        });
        (found, answer)
    }

    /// Every move given, none asking to stop.
    fn all_given(fen: &str) -> Vec<Move> {
        let (found, answer) = given(&Position::from_fen(fen).expect(fen), usize::MAX);
        assert_eq!(answer, ControlFlow::Continue(()), "{fen}");
        found
    }

    /// The moves given are the naive ones, each once.
    #[test]
    fn the_moves_given_are_the_naive_ones() {
        let mut positions = legality_positions();
        positions.extend(random_positions(0x9A27_0000_0000_0062, 400, true, true));
        positions.extend(positions_with_an_en_passant_square());
        let (mut moves, mut promotions, mut castlings, mut en_passant) = (0, 0, 0, 0);
        for position in positions {
            let (found, answer) = given(&position, usize::MAX);
            assert_eq!(answer, ControlFlow::Continue(()), "{}", position.fen());
            let mut tuples: Vec<MoveTuple> = found.into_iter().map(move_tuple).collect();
            tuples.sort();
            assert_eq!(tuples, naive::legal_moves(&position.into_setup()), "{}", position.fen());
            moves += tuples.len();
            promotions += tuples.iter().filter(|tuple| tuple.4.is_some()).count();
            en_passant += tuples.iter().filter(|tuple| tuple.5).count();
            castlings += tuples.iter().filter(|tuple| tuple.6).count();
        }
        assert!(
            moves > 10_000 && promotions > 100 && castlings > 10 && en_passant >= 50,
            "{moves} moves, {promotions} promotions, {castlings} castlings, {en_passant} en passant"
        );
    }

    /// Stopped at any move, the function has been given exactly the moves up to that one, and its answer is returned.
    #[test]
    fn a_break_ends_the_calls_and_is_returned() {
        let mut stops_between_promotions = 0;
        for position in legality_positions()
            .into_iter()
            .chain(positions_with_an_en_passant_square())
        {
            let (all, _) = given(&position, usize::MAX);
            for count in 1..=all.len() {
                let (found, answer) = given(&position, count);
                assert_eq!(answer, ControlFlow::Break(count), "{}", position.fen());
                assert_eq!(found, all[..count], "{}", position.fen());
                stops_between_promotions += usize::from(all.get(count).is_some_and(|following| {
                    following.is_promotion() && following.destination() == all[count - 1].destination()
                }));
            }
        }
        assert!(stops_between_promotions > 10, "{stops_between_promotions}");
    }

    /// Checkmate and stalemate give no move (FIDE Laws, Articles 5.1.1 and 5.2.1), and the function is not called.
    #[test]
    fn a_position_without_a_legal_move_gives_none() {
        let checkmate = "rnb1kbnr/pppp1ppp/8/4p3/6Pq/5P2/PPPPP2P/RNBQKBNR w KQkq - 1 3";
        let stalemate = "7k/5Q2/6K1/8/8/8/8/8 b - - 0 1";
        for fen in [checkmate, stalemate] {
            assert_eq!(all_given(fen), [], "{fen}");
        }
    }

    /// Under a double check only the king moves (FIDE Laws, Article 3.9).
    #[test]
    fn a_double_check_gives_the_king_s_moves_alone() {
        let mut destinations: Vec<Square> = all_given("4k3/8/8/8/8/2B2n2/8/r3K3 w - - 0 1")
            .into_iter()
            .map(|found| {
                assert_eq!(found.origin(), Square::E1);
                found.destination()
            })
            .collect();
        destinations.sort();
        assert_eq!(destinations, [Square::E2, Square::F2]);
    }

    /// A castling, an en passant capture and a promotion are given as what they are (FIDE Laws, Articles 3.8.2, 3.7.4.1 and 3.7.5.1).
    #[test]
    fn the_special_moves_are_given_as_such() {
        let castlings = all_given("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1");
        for destination in [Square::C1, Square::G1] {
            assert!(
                castlings.contains(&Move::castling(Square::E1, destination)),
                "{destination}"
            );
        }
        assert_eq!(castlings.iter().filter(|found| found.is_castling()).count(), 2);
        let en_passant = all_given("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1");
        assert!(en_passant.contains(&Move::en_passant(Square::E5, Square::D6)));
        assert_eq!(en_passant.iter().filter(|found| found.is_capture()).count(), 1);
        let promotions = all_given("r3k3/1P6/8/8/8/8/8/4K3 w - - 0 1");
        for role in [Role::Queen, Role::Rook, Role::Bishop, Role::Knight] {
            for (destination, capture) in [(Square::A8, Some(Role::Rook)), (Square::B8, None)] {
                let promotion = Move::normal(Square::B7, destination, Role::Pawn, capture, Some(role));
                assert!(promotions.contains(&promotion), "{promotion:?}");
            }
        }
    }
}
