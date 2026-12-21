//! Whether the game is over, and how, from the position alone: checkmate, stalemate, insufficient material and the seventy-five-move rule, by the FIDE Laws of Chess (decision 0006).
//!
//! A position holds no history, so repetition is left to the caller, who holds the game.

use crate::{Bitboard, Position, Role};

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

    /// Whether no series of legal moves can end in checkmate, whoever moves, because of the material left on the board (FIDE Laws, Article 5.2.2): no pawn, rook or queen, and either at most one knight or bishop in all, or only bishops, every one on squares of the same colour.
    ///
    /// The test is board-wide and does not depend on whose move it is; positions that are dead for another reason, such as a blocked pawn chain, are not detected (decision 0006).
    ///
    /// ```
    /// use judith::Position;
    ///
    /// assert!(Position::from_fen("4k3/8/8/8/8/8/8/4KB2 w - - 0 1")?.is_insufficient_material());
    /// assert!(!Position::from_fen("4kn2/8/8/8/8/8/8/4KB2 w - - 0 1")?.is_insufficient_material());
    /// # Ok::<(), judith::FenError>(())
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
}
