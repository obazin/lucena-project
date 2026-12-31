//! A part of the legal moves, generated without the others (decision 0024): those between chosen squares, and the captures.
//!
//! The restriction is applied before the generation, never to a full list: a piece left out costs nothing, and the squares left out join the check mask.

use super::{en_passant_moves, generate, generate_from};
use crate::{Bitboard, MoveList, Piece, Position, Role};

impl Position {
    /// The legal moves from a square of `origins` to a square of `destinations`, in an unspecified order: exactly those of [`Position::legal_moves`] whose [`Move::origin`](crate::Move::origin) and [`Move::destination`](crate::Move::destination) are in the two sets, generated without the others. [`Bitboard::FULL`] restricts nothing.
    ///
    /// A square that has no piece of the side to move gives no move, and an empty set neither. Castling is at the squares of the king, which moves two files, not at the rook's; an en passant capture ends on the empty square the pawn passes over, not on the pawn taken. Another piece may go to that square without capturing, so no set of destinations gives the captures alone: [`Position::legal_captures`] does.
    ///
    /// ```
    /// use lucena::{Bitboard, Position, Rank, Square};
    ///
    /// let start = Position::starting();
    /// let knight = start.legal_moves_within(Bitboard::from(Square::G1), Bitboard::FULL);
    /// assert_eq!(knight.len(), 2);
    /// let to_the_fourth_rank = start.legal_moves_within(Bitboard::FULL, Bitboard::from_rank(Rank::Fourth));
    /// assert_eq!(to_the_fourth_rank.len(), 8);
    /// ```
    #[must_use]
    pub fn legal_moves_within(&self, origins: Bitboard, destinations: Bitboard) -> MoveList {
        let mut moves = MoveList::new(self.board());
        match origins.first() {
            Some(origin) if origins.count() == 1 => generate_from(self, origin, destinations, &mut moves),
            _ => generate(self, origins, destinations, &mut moves),
        }
        moves
    }

    /// The legal moves that capture, in an unspecified order: exactly those of [`Position::legal_moves`] for which [`Move::is_capture`](crate::Move::is_capture) is true, en passant and the promotions that take a piece included, generated without the others.
    ///
    /// ```
    /// use lucena::{Position, Square};
    ///
    /// let position = Position::from_fen("4k3/8/8/3pP3/2N5/8/8/4K3 w - d6 0 2")?;
    /// let captures = position.legal_captures();
    /// assert_eq!(captures.len(), 1, "the knight goes to d6 too, and takes nothing there");
    /// let en_passant = captures.get(0).expect("one capture");
    /// assert_eq!((en_passant.origin(), en_passant.destination()), (Square::E5, Square::D6));
    /// assert!(en_passant.is_en_passant());
    /// # Ok::<(), lucena::FenError>(())
    /// ```
    #[must_use]
    pub fn legal_captures(&self) -> MoveList {
        let board = self.board_reference();
        let mover = self.side_to_move();
        let mut captures = self.legal_moves_within(Bitboard::FULL, board.by_color(!mover));
        // The en passant square is empty, so none of these is in the list yet.
        if let Some(king) = board.by_piece(Piece::new(mover, Role::King)).first() {
            en_passant_moves(self, board, king, Bitboard::FULL, &mut captures);
        }
        captures
    }
}

#[cfg(test)]
mod tests {
    use crate::attacks::pawn_attacks;
    use crate::generation::tests::{legality_positions, list_tuples, random_positions};
    use crate::naive::{self, MoveTuple};
    use crate::random::Xorshift;
    use crate::{Bitboard, Move, Piece, Position, Rank, Role, Square};

    fn position(fen: &str) -> Position {
        Position::from_fen(fen).expect(fen)
    }

    /// The moves from `origins` to `destinations` in `fen`, as (origin, destination, promotion), sorted.
    fn within(fen: &str, origins: Bitboard, destinations: Bitboard) -> Vec<(Square, Square, Option<Role>)> {
        let mut found: Vec<_> = position(fen)
            .legal_moves_within(origins, destinations)
            .iter()
            .map(|found| (found.origin(), found.destination(), found.promotion()))
            .collect();
        found.sort();
        found
    }

    /// The positions the parts are compared on: those of the tests of legality, games among them, and random ones with castling rights and en passant squares.
    fn positions() -> Vec<Position> {
        let mut positions = legality_positions();
        positions.extend(random_positions(0x9A27_0000_0000_0058, 400, true, true));
        positions
    }

    /// The positions of random games just after a pawn advanced two squares beside an opposing pawn, so that it may be taken en passant: random setups hold none.
    fn positions_with_an_en_passant_square() -> Vec<Position> {
        let mut generator = Xorshift::new(0xE9A5_0000_0000_0058);
        let mut found = Vec::new();
        for _ in 0..200 {
            let mut current = Position::starting();
            for _ in 0..80 {
                let moves = current.legal_moves();
                let Some(chosen) = moves.get(generator.below(moves.len().max(1))) else {
                    break;
                };
                current = current.play_unchecked(chosen);
                let Some(square) = current.en_passant_square() else {
                    continue;
                };
                let pawns = current.board().by_piece(Piece::new(current.side_to_move(), Role::Pawn));
                if !(pawns & pawn_attacks(!current.side_to_move(), square)).is_empty() {
                    found.push(current);
                }
            }
        }
        found
    }

    /// From any squares to any squares, the moves are the naive ones that start and end there: each square alone, one origin with destinations drawn at random, both sets drawn at random, no square, and every square.
    #[test]
    fn the_moves_within_are_the_naive_ones_between_those_squares() {
        let mut generator = Xorshift::new(0x5E75_0000_0000_0058);
        let mut given = 0;
        for position in positions().into_iter().chain(positions_with_an_en_passant_square()) {
            let naive = naive::legal_moves(&position.into_setup());
            let mut pairs = vec![
                (Bitboard::FULL, Bitboard::FULL),
                (Bitboard::EMPTY, Bitboard::FULL),
                (Bitboard::FULL, Bitboard::EMPTY),
            ];
            for square in Square::ALL {
                pairs.push((Bitboard::from(square), Bitboard::FULL));
                pairs.push((Bitboard::FULL, Bitboard::from(square)));
                pairs.push((Bitboard::from(square), Bitboard::from_bits(generator.next())));
            }
            for _ in 0..32 {
                pairs.push((
                    Bitboard::from_bits(generator.next()),
                    Bitboard::from_bits(generator.next()),
                ));
            }
            for (origins, destinations) in pairs {
                let expected: Vec<MoveTuple> = naive
                    .iter()
                    .copied()
                    .filter(|(origin, destination, ..)| {
                        origins.contains(*origin) && destinations.contains(*destination)
                    })
                    .collect();
                let found = list_tuples(&position.legal_moves_within(origins, destinations));
                assert_eq!(
                    found,
                    expected,
                    "from {origins:?} to {destinations:?} in {}",
                    position.fen()
                );
                given += found.len();
            }
        }
        assert!(given > 100_000, "the parts hold moves: {given}");
    }

    /// An en passant capture goes to the square the pawn passes over (FIDE Laws, Article 3.7.4.1), where another piece may go too, and not to the pawn taken.
    #[test]
    fn an_en_passant_capture_is_at_the_square_passed_over() {
        let plain = "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1";
        let to_the_square = position(plain).legal_moves_within(Bitboard::FULL, Bitboard::from(Square::D6));
        assert_eq!(
            to_the_square.iter().collect::<Vec<_>>(),
            [Move::en_passant(Square::E5, Square::D6)]
        );
        assert_eq!(within(plain, Bitboard::FULL, Bitboard::from(Square::D5)), []);
        assert!(
            within(
                "8/8/8/K2pP2r/8/8/8/4k3 w - d6 0 1",
                Bitboard::FULL,
                Bitboard::from(Square::D6)
            )
            .is_empty(),
            "it would uncover the king along the rank"
        );
        assert_eq!(
            within(
                "8/8/8/3pP3/4K3/8/8/7k w - d6 0 1",
                Bitboard::from(Square::E5),
                Bitboard::FULL
            ),
            [(Square::E5, Square::D6, None)],
            "it takes the pawn that gives check"
        );
        let along_its_pin = position("b6k/8/8/2pP4/8/8/6K1/8 w - c6 0 1");
        for origins in [Bitboard::from(Square::D5), !Bitboard::from(Square::G2)] {
            assert_eq!(
                along_its_pin
                    .legal_moves_within(origins, Bitboard::FULL)
                    .iter()
                    .collect::<Vec<_>>(),
                [Move::en_passant(Square::D5, Square::C6)],
                "the pawn stays between the bishop and its king"
            );
        }
        assert_eq!(
            within(
                "4k3/8/8/3pP3/2N5/8/8/4K3 w - d6 0 1",
                Bitboard::FULL,
                Bitboard::from(Square::D6)
            ),
            [(Square::C4, Square::D6, None), (Square::E5, Square::D6, None)]
        );
    }

    /// Castling starts from the king's square and ends on the king's destination (FIDE Laws, Article 3.8.2): the rook's square selects nothing of it.
    #[test]
    fn castling_is_at_the_squares_of_the_king() {
        let castling = position("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1");
        let is_castling = |origin: Square, destination: Square| {
            castling
                .legal_moves_within(Bitboard::from(origin), Bitboard::from(destination))
                .iter()
                .map(Move::is_castling)
                .collect::<Vec<_>>()
        };
        assert_eq!(is_castling(Square::E1, Square::G1), [true]);
        assert_eq!(is_castling(Square::E1, Square::C1), [true]);
        assert_eq!(is_castling(Square::E1, Square::H1), []);
        assert_eq!(is_castling(Square::E1, Square::A1), []);
        assert_eq!(is_castling(Square::H1, Square::F1), [false], "a move of the rook");
    }

    /// The destination of a promotion gives its four moves (FIDE Laws, Article 3.7.5.1).
    #[test]
    fn a_promotion_gives_its_four_moves() {
        let promoting = "r1n1k3/1P6/8/8/8/8/8/4K3 w - - 0 1";
        for destination in [Square::A8, Square::B8, Square::C8] {
            let found = within(promoting, Bitboard::from(Square::B7), Bitboard::from(destination));
            assert_eq!(found.len(), 4, "{destination}");
        }
    }

    /// Pins and checks hold for a part as for the whole (FIDE Laws, Articles 3.9 and 3.10).
    #[test]
    fn a_part_keeps_pins_and_checks() {
        let pinned = "4r1k1/8/8/8/8/8/4R3/4K3 w - - 0 1";
        let rook = Bitboard::from(Square::E2);
        assert_eq!(within(pinned, rook, Bitboard::from_rank(Rank::Second)), []);
        assert_eq!(
            within(pinned, rook, Bitboard::from(Square::E8)),
            [(Square::E2, Square::E8, None)]
        );
        let not_the_king = !Bitboard::from(Square::E1);
        assert_eq!(
            within("4k3/8/8/8/8/2B5/2NP4/r3K3 w - - 0 1", not_the_king, Bitboard::FULL),
            [(Square::C2, Square::A1, None), (Square::C3, Square::A1, None)],
            "a single check"
        );
        assert!(
            within("4k3/8/8/8/8/2B2n2/8/r3K3 w - - 0 1", not_the_king, Bitboard::FULL).is_empty(),
            "a double check"
        );
    }

    /// The captures are the naive ones, en passant included.
    #[test]
    fn the_captures_are_the_naive_ones() {
        let (mut given, mut en_passant) = (0, 0);
        for position in positions().into_iter().chain(positions_with_an_en_passant_square()) {
            let expected: Vec<MoveTuple> = naive::legal_moves(&position.into_setup())
                .into_iter()
                .filter(|(_, _, _, capture, ..)| capture.is_some())
                .collect();
            let captures = position.legal_captures();
            assert_eq!(list_tuples(&captures), expected, "{}", position.fen());
            assert!(captures.iter().all(Move::is_capture), "{}", position.fen());
            given += captures.len();
            en_passant += captures.iter().filter(|found| found.is_en_passant()).count();
        }
        assert!(
            given > 1_000 && en_passant >= 50,
            "{given} captures, {en_passant} en passant"
        );
    }

    /// Of the moves to the en passant square, only the pawn's captures (FIDE Laws, Article 3.7.4.1); of the promotions, only those that take a piece.
    #[test]
    fn a_quiet_move_is_no_capture() {
        let knight_to_the_square = position("4k3/8/8/3pP3/2N5/8/8/4K3 w - d6 0 1").legal_captures();
        assert_eq!(
            knight_to_the_square.iter().collect::<Vec<_>>(),
            [Move::en_passant(Square::E5, Square::D6)]
        );
        let promoting = position("r1n1k3/1P6/8/8/8/8/8/4K3 w - - 0 1").legal_captures();
        assert_eq!(promoting.len(), 8);
        assert!(promoting.iter().all(|found| found.destination() != Square::B8));
        assert!(Position::starting().legal_captures().is_empty());
    }

    /// Under a check only the captures that answer it are legal, en passant among them, and under a double check only the king's (FIDE Laws, Article 3.9).
    #[test]
    fn a_capture_answers_a_check() {
        let by_en_passant = position("8/8/8/3pP3/4K3/8/8/7k w - d6 0 1").legal_captures();
        assert!(by_en_passant.contains(Move::en_passant(Square::E5, Square::D6)));
        let single = position("4k3/8/8/8/8/2B5/2NP4/r3K3 w - - 0 1").legal_captures();
        assert_eq!(single.len(), 2, "the knight and the bishop take the rook");
        let double = position("4k3/8/8/8/8/2B2n2/8/r3K3 w - - 0 1").legal_captures();
        assert!(
            double.is_empty(),
            "the bishop attacks the rook, and only the king may move"
        );
    }

    /// An empty square and a piece of the other side have no move, and are no error.
    #[test]
    fn squares_without_a_piece_to_move_give_no_move() {
        let start = Position::starting();
        for rank in [
            Rank::Third,
            Rank::Fourth,
            Rank::Fifth,
            Rank::Sixth,
            Rank::Seventh,
            Rank::Eighth,
        ] {
            assert!(
                start
                    .legal_moves_within(Bitboard::from_rank(rank), Bitboard::FULL)
                    .is_empty()
            );
        }
    }
}
