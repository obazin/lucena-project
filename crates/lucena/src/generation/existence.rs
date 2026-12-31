//! Whether any legal move exists, answered at the first one found and without a list (decision 0024).

use super::{Masks, free_pawn_steps, legal_en_passant_origins, one_pawn_reach};
use crate::attacks::{attackers_through, bishop_attacks, king_attacks, knight_attacks, queen_attacks, rook_attacks};
use crate::{Bitboard, Position, Role};

impl Position {
    /// Whether the side to move has a legal move: `!self.legal_moves().is_empty()`, answered at the first move found instead of after generating them all. Without one the game is over, by checkmate or stalemate (FIDE Laws, Articles 5.1.1 and 5.2.1), which [`Position::outcome`] tells apart.
    ///
    /// ```
    /// use lucena::Position;
    ///
    /// assert!(Position::starting().has_legal_move());
    /// let stalemate = Position::from_fen("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1")?;
    /// assert!(!stalemate.has_legal_move());
    /// # Ok::<(), lucena::FenError>(())
    /// ```
    #[must_use]
    pub fn has_legal_move(&self) -> bool {
        let Some(masks) = Masks::of(self) else {
            return false;
        };
        // The likeliest to have one first: the king under a check, the other pieces without. Castling is not looked for: when it is legal, so is the king's step to the square it crosses (FIDE Laws, Article 3.8.2).
        match masks.checkers.count() {
            0 => self.has_move_beside_the_king(&masks) || self.has_king_step(&masks) || self.has_en_passant(&masks),
            1 => self.has_king_step(&masks) || self.has_move_beside_the_king(&masks) || self.has_en_passant(&masks),
            _ => self.has_king_step(&masks),
        }
    }

    /// Whether the king has a legal step, castling aside.
    fn has_king_step(&self, masks: &Masks) -> bool {
        let board = self.board_reference();
        let mover = self.side_to_move();
        let without_king = masks.occupied.without(masks.king);
        (king_attacks(masks.king) & !board.by_color(mover))
            .into_iter()
            .any(|destination| attackers_through(board, destination, !mover, without_king).is_empty())
    }

    /// Whether a pawn may take en passant.
    fn has_en_passant(&self, masks: &Masks) -> bool {
        let board = self.board_reference();
        !legal_en_passant_origins(self, board, masks.king, self.side_to_move(), Bitboard::FULL).is_empty()
    }

    /// Whether a piece other than the king has a legal move, en passant aside, when at most one piece gives check.
    fn has_move_beside_the_king(&self, masks: &Masks) -> bool {
        let board = self.board_reference();
        let mover = self.side_to_move();
        let ours = board.by_color(mover);
        let free = ours & !masks.pinned;
        let of_role = |role: Role| board.by_role(role) & free;
        let goes = |reach: Bitboard| !(reach & masks.targets).is_empty();
        free_pawn_steps(board, mover, of_role(Role::Pawn))
            .into_iter()
            .any(|(destinations, _)| goes(destinations))
            || of_role(Role::Knight)
                .into_iter()
                .any(|origin| goes(knight_attacks(origin)))
            || of_role(Role::Bishop)
                .into_iter()
                .any(|origin| goes(bishop_attacks(origin, masks.occupied)))
            || of_role(Role::Rook)
                .into_iter()
                .any(|origin| goes(rook_attacks(origin, masks.occupied)))
            || of_role(Role::Queen)
                .into_iter()
                .any(|origin| goes(queen_attacks(origin, masks.occupied)))
            || (ours & masks.pinned).into_iter().any(|origin| {
                let reach = match board.role_at(origin) {
                    Some(Role::Pawn) => one_pawn_reach(board, mover, origin),
                    Some(Role::Bishop) => bishop_attacks(origin, masks.occupied),
                    Some(Role::Rook) => rook_attacks(origin, masks.occupied),
                    Some(Role::Queen) => queen_attacks(origin, masks.occupied),
                    // A pinned knight never moves.
                    _ => Bitboard::EMPTY,
                };
                !(reach & masks.allowed(origin)).is_empty()
            })
    }
}

#[cfg(test)]
mod tests {
    use crate::generation::tests::{legality_positions, random_positions};
    use crate::naive;
    use crate::random::Xorshift;
    use crate::{Bitboard, CastlingSide, File, Move, Position, Square};

    fn position(fen: &str) -> Position {
        Position::from_fen(fen).expect(fen)
    }

    /// Whether a move is of the kind a position is built for.
    type IsExpected = fn(Move) -> bool;

    /// Every position of random games, each played until it has no legal move or 400 plies.
    fn positions_of_whole_games(games: usize) -> Vec<Position> {
        let mut generator = Xorshift::new(0x6A3E_0000_0000_0059);
        let mut positions = Vec::new();
        for _ in 0..games {
            let mut current = Position::starting();
            for _ in 0..400 {
                positions.push(current);
                let moves = current.legal_moves();
                let Some(chosen) = moves.get(generator.below(moves.len().max(1))) else {
                    break;
                };
                current = current.play_unchecked(chosen);
            }
        }
        positions
    }

    /// The answer is the naive generator's, in games played to their end and in random setups, whose sides with few pieces often have no move.
    #[test]
    fn a_move_exists_when_the_naive_generator_finds_one() {
        let mut positions = legality_positions();
        positions.extend(positions_of_whole_games(40));
        positions.extend(random_positions(0x59E7_0000_0000_0059, 4_000, true, true));
        let (mut checkmates, mut stalemates) = (0, 0);
        for position in positions {
            let expected = !naive::legal_moves(&position.into_setup()).is_empty();
            assert_eq!(position.has_legal_move(), expected, "{}", position.fen());
            if !expected {
                checkmates += usize::from(position.is_check());
                stalemates += usize::from(!position.is_check());
            }
        }
        assert!(
            checkmates >= 5 && stalemates >= 1,
            "{checkmates} checkmates, {stalemates} stalemates"
        );
    }

    /// No legal move: checkmate, under a single and a double check, and stalemate (FIDE Laws, Articles 5.1.1 and 5.2.1).
    #[test]
    fn mate_and_stalemate_have_no_move() {
        for fen in [
            "rnb1kbnr/pppp1ppp/8/4p3/6Pq/5P2/PPPPP2P/RNBQKBNR w KQkq - 1 3",
            "6rk/8/8/7Q/8/8/8/B3K3 b - - 0 1",
            "7k/5Q2/6K1/8/8/8/8/8 b - - 0 1",
        ] {
            assert!(!position(fen).has_legal_move(), "{fen}");
        }
        assert_eq!(
            position("6rk/8/8/7Q/8/8/8/B3K3 b - - 0 1").checkers().count(),
            2,
            "the rook could answer either check alone"
        );
    }

    /// The only legal moves are of one kind, which the answer must not miss: the king's out of a double check, an en passant capture (FIDE Laws, Article 3.7.4.1), in answer to a check too, a promotion, those of a pinned piece along its pin, by a bishop, a queen, a rook, by a pawn advancing and by a pawn capturing its pinner, and a block of a check by a pawn's double step.
    #[test]
    fn a_single_kind_of_move_is_found() {
        let is_king_step: IsExpected = |found| found.origin() == Square::E1;
        let cases: [(&str, IsExpected); 10] = [
            ("4k3/8/8/8/8/2B2n2/8/r3K3 w - - 0 1", is_king_step),
            ("4k3/8/4p3/3pP3/8/8/5q2/7K w - d6 0 1", Move::is_en_passant),
            ("8/8/8/Pp6/K1k5/8/1b6/8 w - b6 0 1", Move::is_en_passant),
            ("4k3/P7/8/8/8/8/5q2/7K w - - 0 1", Move::is_promotion),
            ("8/7p/8/5k2/4b2q/8/b5Bb/7K w - - 0 1", |found| {
                found.origin() == Square::G2
            }),
            ("8/8/8/8/8/8/k4q2/r1Q4K w - - 0 1", |found| found.origin() == Square::C1),
            ("rr2k3/8/8/8/8/8/R7/K7 w - - 0 1", |found| found.origin() == Square::A2),
            ("rr2k3/8/8/8/8/8/P7/K7 w - - 0 1", |found| found.origin() == Square::A2),
            ("4k3/8/8/8/8/1pb5/1Pp5/K7 w - - 0 1", |found| {
                found.origin() == Square::B2 && found.destination() == Square::C3
            }),
            ("4k3/8/6p1/8/r6K/8/4P1q1/8 w - - 0 1", |found| {
                found.origin() == Square::E2 && found.destination() == Square::E4
            }),
        ];
        for (fen, is_expected) in cases {
            let position = position(fen);
            let moves = position.legal_moves();
            assert!(!moves.is_empty() && moves.iter().all(is_expected), "{fen}: {moves:?}");
            assert!(position.has_legal_move(), "{fen}");
        }
    }

    /// Castling is not looked for: whenever it is legal, so is the king's step to the square it crosses, which is empty and not attacked (FIDE Laws, Article 3.8.2).
    #[test]
    fn castling_is_never_the_only_move() {
        let mut positions = legality_positions();
        positions.extend(positions_of_whole_games(40));
        positions.extend(random_positions(0xCA57_0000_0000_0059, 4_000, true, false));
        let mut castlings = 0;
        for position in positions {
            for castling in position.legal_moves().iter().filter(|found| found.is_castling()) {
                let crossed = match castling.castling_side() {
                    Some(CastlingSide::King) => File::F,
                    _ => File::D,
                };
                let step = position.legal_moves_within(
                    Bitboard::from(castling.origin()),
                    Bitboard::from(Square::new(crossed, castling.origin().rank())),
                );
                assert_eq!(step.len(), 1, "{castling:?} in {}", position.fen());
                castlings += 1;
            }
        }
        assert!(castlings > 50, "{castlings}");
    }
}
