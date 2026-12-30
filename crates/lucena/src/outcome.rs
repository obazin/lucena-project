//! Whether the game is over, and how, from the position alone: checkmate, stalemate, insufficient material and the seventy-five-move rule, by the FIDE Laws of Chess (decision 0006).
//!
//! A position holds no history, so repetition is left to the caller, who holds the game.

use crate::{Bitboard, Color, Position, Role};

/// How a game ended, decided from the position alone (decision 0006).
///
/// ```
/// use lucena::{Color, Outcome, Position};
///
/// let fools_mate = Position::from_fen("rnb1kbnr/pppp1ppp/8/4p3/6Pq/5P2/PPPPP2P/RNBQKBNR w KQkq - 1 3")?;
/// assert_eq!(fools_mate.outcome(), Some(Outcome::Checkmate { winner: Color::Black }));
/// assert_eq!(fools_mate.outcome().and_then(|outcome| outcome.winner()), Some(Color::Black));
/// assert_eq!(Position::starting().outcome(), None);
/// # Ok::<(), lucena::FenError>(())
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[non_exhaustive]
pub enum Outcome {
    /// The side to move is checkmated, and `winner` gave the mate (FIDE Laws, Article 5.1.1).
    Checkmate {
        /// The side that gave the mate.
        winner: Color,
    },
    /// The side to move has no legal move and is not in check: a draw (FIDE Laws, Article 5.2.1).
    Stalemate,
    /// The material on the board cannot mate, whoever moves: a dead position, drawn (FIDE Laws, Article 5.2.2; [`Position::is_insufficient_material`]).
    InsufficientMaterial,
    /// Seventy-five moves by each player without a pawn move or a capture: a draw (FIDE Laws, Article 9.6.2).
    SeventyFiveMoveRule,
}

impl Outcome {
    /// The side that won, or `None` for a draw.
    #[must_use]
    pub const fn winner(self) -> Option<Color> {
        match self {
            Outcome::Checkmate { winner } => Some(winner),
            Outcome::Stalemate | Outcome::InsufficientMaterial | Outcome::SeventyFiveMoveRule => None,
        }
    }
}

/// The halfmove clock from which a player may claim a draw: fifty moves by each player (FIDE Laws, Article 9.3.2).
const FIFTY_MOVES: u32 = 100;

/// The halfmove clock from which the game is drawn: seventy-five moves by each player (FIDE Laws, Article 9.6.2).
const SEVENTY_FIVE_MOVES: u32 = 150;

impl Position {
    /// Whether the side to move is checkmated: in check, with no legal move (FIDE Laws, Article 5.1.1).
    ///
    /// ```
    /// use lucena::Position;
    ///
    /// let fools_mate = Position::from_fen("rnb1kbnr/pppp1ppp/8/4p3/6Pq/5P2/PPPPP2P/RNBQKBNR w KQkq - 1 3")?;
    /// assert!(fools_mate.is_checkmate());
    /// assert!(!Position::starting().is_checkmate());
    /// # Ok::<(), lucena::FenError>(())
    /// ```
    #[must_use]
    pub fn is_checkmate(&self) -> bool {
        self.is_check() && self.legal_moves().is_empty()
    }

    /// Whether the side to move is stalemated: not in check, with no legal move (FIDE Laws, Article 5.2.1).
    #[must_use]
    pub fn is_stalemate(&self) -> bool {
        !self.is_check() && self.legal_moves().is_empty()
    }

    /// Whether no series of legal moves can end in checkmate, whoever moves, because of the material left on the board (FIDE Laws, Article 5.2.2): no pawn, rook or queen, and either at most one knight or bishop in all, or only bishops, every one on squares of the same colour.
    ///
    /// The test is board-wide and does not depend on whose move it is; positions that are dead for another reason, such as a blocked pawn chain, are not detected (decision 0006).
    ///
    /// ```
    /// use lucena::Position;
    ///
    /// assert!(Position::from_fen("4k3/8/8/8/8/8/8/4KB2 w - - 0 1")?.is_insufficient_material());
    /// assert!(!Position::from_fen("4kn2/8/8/8/8/8/8/4KB2 w - - 0 1")?.is_insufficient_material());
    /// # Ok::<(), lucena::FenError>(())
    /// ```
    #[must_use]
    pub fn is_insufficient_material(&self) -> bool {
        let board = self.board();
        let heavy = board.by_role(Role::Pawn) | board.by_role(Role::Rook) | board.by_role(Role::Queen);
        if !heavy.is_empty() {
            return false;
        }
        let knights = board.by_role(Role::Knight);
        let bishops = board.by_role(Role::Bishop);
        if (knights | bishops).count() <= 1 {
            return true;
        }
        knights.is_empty()
            && ((bishops & Bitboard::LIGHT_SQUARES).is_empty() || (bishops & Bitboard::DARK_SQUARES).is_empty())
    }

    /// Whether the game is over, and how: the first that holds of checkmate, stalemate, insufficient material and the seventy-five-move rule, in that order (decision 0006). Checkmate takes precedence over the seventy-five-move rule, as Article 9.6.2 says.
    ///
    /// Checkmate is reported whatever the halfmove clock: in a game played under the Laws, a clock above 150 cannot arise, since the game ended when it reached 150.
    ///
    /// `None` does not rule out every draw. Repetition is not decided: it needs the game's history, which a position does not hold. A position dead for a reason other than its material, such as locked pawns or a single legal move that leaves bare kings, is not detected (decision 0006).
    #[must_use]
    pub fn outcome(&self) -> Option<Outcome> {
        let no_legal_move = self.legal_moves().is_empty();
        if no_legal_move && self.is_check() {
            Some(Outcome::Checkmate {
                winner: !self.side_to_move(),
            })
        } else if no_legal_move {
            Some(Outcome::Stalemate)
        } else if self.is_insufficient_material() {
            Some(Outcome::InsufficientMaterial)
        } else if self.halfmove_clock() >= SEVENTY_FIVE_MOVES {
            Some(Outcome::SeventyFiveMoveRule)
        } else {
            None
        }
    }

    /// Whether the halfmove clock has reached the fifty-move threshold: the last fifty moves of each player saw no pawn move and no capture, the clock is 100 or more (FIDE Laws, Article 9.3).
    ///
    /// It reads the clock alone. A claim is only made in a game still going: when [`Position::outcome`] is `None`, the player to move may then claim a draw (Article 9.3.2). A player about to make a move after which the threshold holds may claim it too (Article 9.3.1): ask this, and `outcome`, of the position after that move, where the claimant is no longer the player to move. The claim is not an outcome: the game goes on until a player makes it.
    #[must_use]
    pub const fn can_claim_fifty_move_draw(&self) -> bool {
        self.halfmove_clock() >= FIFTY_MOVES
    }
}

#[cfg(test)]
mod tests {
    use super::Outcome;
    use crate::{Color, Position, Setup};

    fn position(fen: &str) -> Position {
        Position::from_fen(fen).expect(fen)
    }

    /// In check with no legal move is checkmate, for either colour (FIDE Laws, Article 5.1.1).
    #[test]
    fn checkmate_is_check_with_no_legal_move() {
        for fen in [
            "rnb1kbnr/pppp1ppp/8/4p3/6Pq/5P2/PPPPP2P/RNBQKBNR w KQkq - 1 3",
            "R5k1/5ppp/8/8/8/8/8/6K1 b - - 0 1",
        ] {
            assert!(position(fen).is_checkmate(), "{fen}");
            assert!(!position(fen).is_stalemate(), "{fen}");
        }
    }

    /// Not in check with no legal move is stalemate, for either colour (FIDE Laws, Article 5.2.1).
    #[test]
    fn stalemate_is_no_legal_move_out_of_check() {
        for fen in ["8/8/8/8/8/5k2/5p2/5K2 w - - 0 1", "k7/2Q5/1K6/8/8/8/8/8 b - - 0 1"] {
            assert!(position(fen).is_stalemate(), "{fen}");
            assert!(!position(fen).is_checkmate(), "{fen}");
        }
    }

    /// A check the king can leave, and a position with moves, are neither.
    #[test]
    fn a_position_with_legal_moves_is_neither() {
        for fen in [
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            "4k3/8/8/8/8/8/8/4K1r1 w - - 0 1",
        ] {
            assert!(!position(fen).is_checkmate(), "{fen}");
            assert!(!position(fen).is_stalemate(), "{fen}");
        }
    }

    /// Material with which no mate is possible: a lone minor piece, or bishops all on one colour (FIDE Laws, Article 5.2.2).
    #[test]
    fn insufficient_material_is_a_lone_minor_piece_or_bishops_on_one_colour() {
        for fen in [
            "4k3/8/8/8/8/8/8/4K3 w - - 0 1",
            "4k3/8/8/8/8/8/8/4KN2 w - - 0 1",
            "4kn2/8/8/8/8/8/8/4K3 b - - 0 1",
            "4k3/8/8/8/8/8/8/4KB2 w - - 0 1",
            "4kb2/8/8/8/8/8/8/4K3 w - - 0 1",
            "2b1k3/8/4b3/8/8/8/8/1B2KB2 w - - 0 1",
            "4kb2/8/3b4/8/8/8/8/2B1K3 b - - 0 1",
        ] {
            assert!(position(fen).is_insufficient_material(), "{fen}");
        }
    }

    /// Material with which some series of legal moves mates (FIDE Laws, Article 5.2.2).
    #[test]
    fn mating_material_is_not_insufficient() {
        for fen in [
            "4kn2/8/8/8/8/8/8/4KN2 w - - 0 1",
            "4kn2/8/8/8/8/8/8/4KB2 w - - 0 1",
            "4k3/8/8/8/8/8/8/1N2K1N1 w - - 0 1",
            "4k3/8/8/8/8/8/8/2B1KB2 w - - 0 1",
            "4kb2/8/8/8/8/8/8/4KB2 w - - 0 1",
            "4k3/8/8/8/8/8/4P3/4K3 w - - 0 1",
            "4k3/4p3/8/8/8/8/8/4KB2 w - - 0 1",
            "4k3/8/8/8/8/8/8/R3K3 w - - 0 1",
            "4k3/8/8/8/8/8/8/3QK3 w - - 0 1",
            "3qk3/8/8/8/8/8/8/4KB2 w - - 0 1",
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        ] {
            assert!(!position(fen).is_insufficient_material(), "{fen}");
        }
    }

    fn with_clock(fen: &str, halfmoves: u32) -> Position {
        let mut setup = Setup::from_fen(fen).expect(fen);
        setup.set_halfmove_clock(halfmoves);
        Position::from_setup(setup).expect(fen)
    }

    /// Each ending, with its winner.
    #[test]
    fn the_outcome_names_the_ending_and_its_winner() {
        let white_mated = position("rnb1kbnr/pppp1ppp/8/4p3/6Pq/5P2/PPPPP2P/RNBQKBNR w KQkq - 1 3");
        assert_eq!(white_mated.outcome(), Some(Outcome::Checkmate { winner: Color::Black }));
        let black_mated = position("R5k1/5ppp/8/8/8/8/8/6K1 b - - 0 1");
        assert_eq!(black_mated.outcome(), Some(Outcome::Checkmate { winner: Color::White }));
        assert_eq!(
            position("8/8/8/8/8/5k2/5p2/5K2 w - - 0 1").outcome(),
            Some(Outcome::Stalemate)
        );
        assert_eq!(
            position("4k3/8/8/8/8/8/8/4KN2 w - - 0 1").outcome(),
            Some(Outcome::InsufficientMaterial)
        );
        let quiet = "4k3/8/8/8/8/8/8/R3K3 w - - 0 1";
        assert_eq!(with_clock(quiet, 150).outcome(), Some(Outcome::SeventyFiveMoveRule));
        assert_eq!(position(quiet).outcome(), None);
        assert_eq!(Position::starting().outcome(), None);
        assert_eq!(Outcome::Checkmate { winner: Color::White }.winner(), Some(Color::White));
        assert_eq!(Outcome::Checkmate { winner: Color::Black }.winner(), Some(Color::Black));
        for draw in [
            Outcome::Stalemate,
            Outcome::InsufficientMaterial,
            Outcome::SeventyFiveMoveRule,
        ] {
            assert_eq!(draw.winner(), None, "{draw:?}");
        }
    }

    /// Seventy-five moves each, a halfmove clock of 150, end the game; 149 does not (FIDE Laws, Article 9.6.2).
    #[test]
    fn the_seventy_five_move_rule_starts_at_a_clock_of_150() {
        let quiet = "4k3/8/8/8/8/8/8/R3K3 w - - 0 1";
        assert_eq!(with_clock(quiet, 149).outcome(), None);
        assert_eq!(with_clock(quiet, 150).outcome(), Some(Outcome::SeventyFiveMoveRule));
        assert_eq!(
            with_clock(quiet, u32::MAX).outcome(),
            Some(Outcome::SeventyFiveMoveRule)
        );
    }

    /// Checkmate takes precedence over the seventy-five-move rule (FIDE Laws, Article 9.6.2); stalemate and dead positions end the game on their own (Articles 5.2.1 and 5.2.2).
    #[test]
    fn the_board_decides_before_the_clock() {
        let mated = with_clock("R5k1/5ppp/8/8/8/8/8/6K1 b - - 0 1", 150);
        assert_eq!(mated.outcome(), Some(Outcome::Checkmate { winner: Color::White }));
        assert_eq!(
            with_clock("8/8/8/8/8/5k2/5p2/5K2 w - - 0 1", 150).outcome(),
            Some(Outcome::Stalemate)
        );
        assert_eq!(
            with_clock("4k3/8/8/8/8/8/8/4K3 w - - 0 1", 150).outcome(),
            Some(Outcome::InsufficientMaterial)
        );
    }

    /// Fifty moves each, a halfmove clock of 100, allow the claim; 99 does not (FIDE Laws, Article 9.3.2).
    #[test]
    fn the_fifty_move_claim_starts_at_a_clock_of_100() {
        let quiet = "4k3/8/8/8/8/8/8/R3K3 w - - 0 1";
        assert!(!with_clock(quiet, 99).can_claim_fifty_move_draw());
        assert!(with_clock(quiet, 100).can_claim_fifty_move_draw());
        assert_eq!(with_clock(quiet, 100).outcome(), None, "a claim is not an outcome");
        assert!(with_clock(quiet, 150).can_claim_fifty_move_draw());
        let mated = with_clock("R5k1/5ppp/8/8/8/8/8/6K1 b - - 0 1", 120);
        assert!(
            mated.can_claim_fifty_move_draw() && mated.outcome().is_some(),
            "the clock alone, the game over"
        );
    }

    /// Checkmate is reported whatever the clock, even above 150, which no game played under the Laws reaches (decision 0006).
    #[test]
    fn checkmate_is_reported_whatever_the_clock() {
        let mated = with_clock("R5k1/5ppp/8/8/8/8/8/6K1 b - - 0 1", 151);
        assert_eq!(mated.outcome(), Some(Outcome::Checkmate { winner: Color::White }));
    }

    /// Positions dead for a reason other than their material are not detected (decision 0006): a single legal move that leaves bare kings, and locked pawns.
    #[test]
    fn positions_dead_for_another_reason_are_not_detected() {
        for fen in [
            "kR6/8/1K6/8/8/8/8/8 b - - 0 1",
            "4k3/8/8/1p1p1p1p/1P1P1P1P/8/8/4K3 w - - 0 1",
        ] {
            assert_eq!(position(fen).outcome(), None, "{fen}");
        }
    }
}
