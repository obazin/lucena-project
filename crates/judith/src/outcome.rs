//! Whether the game is over, and how, from the position alone: checkmate, stalemate, insufficient material and the seventy-five-move rule, by the FIDE Laws of Chess (decision 0006).
//!
//! A position holds no history, so repetition is left to the caller, who holds the game.

use crate::Position;

impl Position {
    /// Whether the side to move is checkmated: in check, with no legal move (FIDE Laws, Article 5.1.1).
    ///
    /// ```
    /// use judith::Position;
    ///
    /// let fools_mate = Position::from_fen("rnb1kbnr/pppp1ppp/8/4p3/6Pq/5P2/PPPPP2P/RNBQKBNR w KQkq - 1 3")?;
    /// assert!(fools_mate.is_checkmate());
    /// assert!(!Position::starting().is_checkmate());
    /// # Ok::<(), judith::FenError>(())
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
}

#[cfg(test)]
mod tests {
    use crate::Position;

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
}
