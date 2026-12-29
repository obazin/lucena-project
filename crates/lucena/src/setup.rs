//! A setup: the six fields of a position as FEN writes them, not yet validated.
//!
//! A setup is what a FEN or an EPD record holds, and what a program builds in code before asking for a position: the board, the side to move, the castling rights, the en passant square and the two counters. Each field takes any value FEN can write, the counters up to `u32::MAX`, so every setup writes a FEN its reader accepts; whether the values make a position that can be played is checked when a position is built from the setup.

use core::num::NonZeroU32;

use crate::{Board, CastlingRights, Color, FenSyntaxError, Rank, Square};

/// The six fields of a position, as the PGN standard's FEN gives them (section 16.1.3), not yet validated.
///
/// ```
/// use lucena::{Color, Setup, Square};
///
/// let mut setup = Setup::starting();
/// setup.set_side_to_move(Color::Black);
/// setup.set_en_passant_square(Some(Square::E3))?;
/// assert_eq!(setup.side_to_move(), Color::Black);
/// assert_eq!(setup.fullmove_number().get(), 1);
/// assert!(setup.set_en_passant_square(Some(Square::E4)).is_err());
/// # Ok::<(), lucena::FenSyntaxError>(())
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Setup {
    board: Board,
    side_to_move: Color,
    castling_rights: CastlingRights,
    en_passant_square: Option<Square>,
    halfmove_clock: u32,
    fullmove_number: NonZeroU32,
}

/// Whether `square` is on the rank an en passant square can be on: rank 3 after White's advance, rank 6 after Black's.
const fn is_en_passant_rank(square: Square) -> bool {
    matches!(square.rank(), Rank::Third | Rank::Sixth)
}

impl Setup {
    /// The start of a game: the starting arrangement (FIDE Laws of Chess, Article 2.3), White to move, the four castling rights, no en passant square, a halfmove clock of 0 and the fullmove number 1.
    #[must_use]
    pub const fn starting() -> Setup {
        Setup {
            board: Board::starting(),
            side_to_move: Color::White,
            castling_rights: CastlingRights::ALL,
            en_passant_square: None,
            halfmove_clock: 0,
            fullmove_number: NonZeroU32::MIN,
        }
    }

    /// A setup of these six fields, unchecked: for the position after a move, whose fields the move already makes valid.
    #[must_use]
    pub(crate) const fn from_fields(
        board: Board,
        side_to_move: Color,
        castling_rights: CastlingRights,
        en_passant_square: Option<Square>,
        halfmove_clock: u32,
        fullmove_number: NonZeroU32,
    ) -> Setup {
        debug_assert!(
            match en_passant_square {
                Some(square) => is_en_passant_rank(square),
                None => true,
            },
            "an en passant square is on rank 3 or 6"
        );
        Setup {
            board,
            side_to_move,
            castling_rights,
            en_passant_square,
            halfmove_clock,
            fullmove_number,
        }
    }

    /// The pieces on the board.
    #[must_use]
    pub const fn board(&self) -> Board {
        self.board
    }

    /// The pieces on the board, borrowed, for the code that reads it many times without copying it.
    #[must_use]
    pub(crate) const fn board_reference(&self) -> &Board {
        &self.board
    }

    /// Replaces the pieces on the board.
    pub const fn set_board(&mut self, board: Board) {
        self.board = board;
    }

    /// The side whose turn it is.
    #[must_use]
    pub const fn side_to_move(&self) -> Color {
        self.side_to_move
    }

    /// Sets the side whose turn it is.
    pub const fn set_side_to_move(&mut self, color: Color) {
        self.side_to_move = color;
    }

    /// The castling rights both sides still hold.
    #[must_use]
    pub const fn castling_rights(&self) -> CastlingRights {
        self.castling_rights
    }

    /// Sets the castling rights.
    pub const fn set_castling_rights(&mut self, rights: CastlingRights) {
        self.castling_rights = rights;
    }

    /// The square a pawn passed over in a two-square advance on the last move, if the last move was one (PGN standard, section 16.1.3.4), whether or not a pawn can capture there.
    #[must_use]
    pub const fn en_passant_square(&self) -> Option<Square> {
        self.en_passant_square
    }

    /// Sets the en passant square, or clears it with `None`.
    ///
    /// The square is one FEN can write: on rank 3 or rank 6 (PGN standard, section 16.1.3.4), so that every setup writes a FEN its reader accepts. Whether it agrees with the board and the side to move is checked when a position is built from the setup.
    ///
    /// # Errors
    ///
    /// [`FenSyntaxError::EnPassantSquare`] for a square on another rank; the setup is left as it was.
    pub const fn set_en_passant_square(&mut self, square: Option<Square>) -> Result<(), FenSyntaxError> {
        if let Some(square) = square
            && !is_en_passant_rank(square)
        {
            return Err(FenSyntaxError::EnPassantSquare);
        }
        self.en_passant_square = square;
        Ok(())
    }

    /// The halfmoves since the last capture or pawn move, which the fifty-move rule counts.
    #[must_use]
    pub const fn halfmove_clock(&self) -> u32 {
        self.halfmove_clock
    }

    /// Sets the halfmove clock.
    pub const fn set_halfmove_clock(&mut self, halfmoves: u32) {
        self.halfmove_clock = halfmoves;
    }

    /// The number of the current move: 1 at the start, increased after each move of Black.
    #[must_use]
    pub const fn fullmove_number(&self) -> NonZeroU32 {
        self.fullmove_number
    }

    /// Sets the fullmove number.
    pub const fn set_fullmove_number(&mut self, number: NonZeroU32) {
        self.fullmove_number = number;
    }
}

#[cfg(test)]
mod tests {
    use core::num::NonZeroU32;

    use super::Setup;
    use crate::{Board, CastlingRights, CastlingSide, Color, FenSyntaxError, Rank, Square};

    type Fields = (Board, Color, CastlingRights, Option<Square>, u32, NonZeroU32);

    /// A change made through a setter, and the same change made to the expected fields.
    type Change = (fn(&mut Setup), fn(&mut Fields));

    fn fields(setup: &Setup) -> Fields {
        (
            setup.board(),
            setup.side_to_move(),
            setup.castling_rights(),
            setup.en_passant_square(),
            setup.halfmove_clock(),
            setup.fullmove_number(),
        )
    }

    /// FIDE Laws of Chess, Article 2.3, and the first FEN of the PGN standard, section 16.1.4: the starting arrangement, White to move, the four rights, no en passant square, no halfmove yet, the first move.
    #[test]
    fn the_starting_setup_is_the_start_of_a_game() {
        let setup = Setup::starting();
        assert_eq!(
            fields(&setup),
            (
                Board::starting(),
                Color::White,
                CastlingRights::ALL,
                None,
                0,
                NonZeroU32::MIN
            )
        );
    }

    #[test]
    fn each_setter_changes_its_own_field() {
        let starting = fields(&Setup::starting());
        let changes: [Change; 6] = [
            (
                |setup| setup.set_board(Board::empty()),
                |fields| fields.0 = Board::empty(),
            ),
            (
                |setup| setup.set_side_to_move(Color::Black),
                |fields| fields.1 = Color::Black,
            ),
            (
                |setup| {
                    let mut rights = CastlingRights::ALL;
                    rights.remove(Color::Black, CastlingSide::Queen);
                    setup.set_castling_rights(rights);
                },
                |fields| fields.2.remove(Color::Black, CastlingSide::Queen),
            ),
            (
                |setup| assert_eq!(setup.set_en_passant_square(Some(Square::E3)), Ok(())),
                |fields| fields.3 = Some(Square::E3),
            ),
            (|setup| setup.set_halfmove_clock(7), |fields| fields.4 = 7),
            (
                |setup| setup.set_fullmove_number(NonZeroU32::MIN.saturating_add(11)),
                |fields| fields.5 = NonZeroU32::MIN.saturating_add(11),
            ),
        ];
        for (index, (change, expected_change)) in changes.into_iter().enumerate() {
            let mut setup = Setup::starting();
            change(&mut setup);
            let mut expected = starting;
            expected_change(&mut expected);
            assert_eq!(fields(&setup), expected, "setter {index}");
        }
    }

    /// FEN writes an en passant square on rank 3 or 6 only (PGN standard, section 16.1.3.4), so a setup holds no other: every setup writes a FEN its reader accepts.
    #[test]
    fn the_en_passant_square_is_on_rank_3_or_6() {
        for square in Square::ALL {
            let mut setup = Setup::starting();
            let allowed = matches!(square.rank(), Rank::Third | Rank::Sixth);
            let expected = if allowed {
                Ok(())
            } else {
                Err(FenSyntaxError::EnPassantSquare)
            };
            assert_eq!(setup.set_en_passant_square(Some(square)), expected, "{square}");
            assert_eq!(setup.en_passant_square(), allowed.then_some(square), "{square}");
        }
        let mut setup = Setup::starting();
        assert_eq!(setup.set_en_passant_square(Some(Square::C6)), Ok(()));
        assert_eq!(
            setup.set_en_passant_square(Some(Square::C5)),
            Err(FenSyntaxError::EnPassantSquare)
        );
        assert_eq!(setup.en_passant_square(), Some(Square::C6));
        assert_eq!(setup.set_en_passant_square(None), Ok(()));
        assert_eq!(setup.en_passant_square(), None);
    }
}
