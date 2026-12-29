//! Playing a move: the position after it.
//!
//! A position is `Copy` and never changes once built (`lucena/docs/design.md`): playing a move returns the next position, and there is no undo. [`Position::play`] checks the move first; [`Position::play_unchecked`] trusts the caller, for moves already known legal, such as those of [`Position::legal_moves`] or of a game replayed after its notation was checked.

use core::fmt::{self, Display, Formatter};

use crate::zobrist::{WHITE_TO_MOVE, castling_change_key, piece_key};
use crate::{CastlingRights, CastlingSide, Color, File, Move, Piece, Position, Rank, Role, Setup, Square};

/// Why [`Position::play`] refused a move: it is not one of the position's legal moves.
///
/// ```
/// use lucena::Position;
///
/// let start = Position::starting();
/// let other = Position::from_fen("4k3/8/8/8/8/8/8/4K2R w K - 0 1")?;
/// let castling = other.legal_moves().iter().find(|candidate| candidate.is_castling());
/// let castling = castling.expect("White may castle");
/// let error = start.play(castling).unwrap_err();
/// assert_eq!(error.chess_move(), castling);
/// assert_eq!(error.to_string(), "the move from e1 to g1 is not legal in this position");
/// # Ok::<(), lucena::FenError>(())
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct IllegalMoveError {
    chess_move: Move,
}

impl IllegalMoveError {
    /// The move that was refused.
    #[must_use]
    pub const fn chess_move(&self) -> Move {
        self.chess_move
    }
}

impl Display for IllegalMoveError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let refused = self.chess_move;
        write!(
            formatter,
            "the move from {} to {}",
            refused.origin(),
            refused.destination()
        )?;
        if let Some(promotion) = refused.promotion() {
            let name = match promotion {
                Role::Pawn => "a pawn",
                Role::Knight => "a knight",
                Role::Bishop => "a bishop",
                Role::Rook => "a rook",
                Role::Queen => "a queen",
                Role::King => "a king",
            };
            write!(formatter, " promoting to {name}")?;
        }
        formatter.write_str(" is not legal in this position")
    }
}

impl core::error::Error for IllegalMoveError {}

/// The squares whose king or rook, moved or captured, ends a castling right: the kings' and the rooks' starting squares, with the rights each ends (FIDE Laws, Article 3.8.2.1).
const CASTLING_SQUARES: [(Square, Color, &[CastlingSide]); 6] = [
    (Square::E1, Color::White, &[CastlingSide::King, CastlingSide::Queen]),
    (Square::H1, Color::White, &[CastlingSide::King]),
    (Square::A1, Color::White, &[CastlingSide::Queen]),
    (Square::E8, Color::Black, &[CastlingSide::King, CastlingSide::Queen]),
    (Square::H8, Color::Black, &[CastlingSide::King]),
    (Square::A8, Color::Black, &[CastlingSide::Queen]),
];

impl Position {
    /// The position after `chess_move`, or an [`IllegalMoveError`] when it is not one of this position's legal moves.
    ///
    /// ```
    /// use lucena::{Position, Square};
    ///
    /// let start = Position::starting();
    /// let advance = start
    ///     .legal_moves()
    ///     .iter()
    ///     .find(|candidate| candidate.origin() == Square::E2 && candidate.destination() == Square::E4);
    /// let after = start.play(advance.expect("1. e4 is legal"))?;
    /// assert_eq!(after.fen().to_string(), "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1");
    /// # Ok::<(), lucena::IllegalMoveError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`IllegalMoveError`] when the move is not legal here: [`Position::is_legal`] is false.
    pub fn play(&self, chess_move: Move) -> Result<Position, IllegalMoveError> {
        if self.is_legal(chess_move) {
            Ok(self.play_unchecked(chess_move))
        } else {
            Err(IllegalMoveError { chess_move })
        }
    }

    /// The position after `chess_move`, which is not checked.
    ///
    /// The piece moves and promotes; castling moves the rook too; en passant removes the pawn taken. A castling right ends when its king or rook leaves its starting square or the rook is taken there. The en passant square is set after every advance of two squares, whether or not a pawn can take (decision 0002), and cleared after any other move. The halfmove clock goes back to 0 after a pawn move or a capture and counts up otherwise; the fullmove number counts up after Black's move; both stop at their largest value.
    ///
    /// ```
    /// use lucena::{Position, San};
    ///
    /// let mut position = Position::starting();
    /// for text in ["e4", "e5", "Nf3"] {
    ///     let chess_move = San::parse(text)?.to_move(&position)?;
    ///     position = position.play_unchecked(chess_move);
    /// }
    /// assert_eq!(position.fen().to_string(), "rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Preconditions
    ///
    /// `chess_move` is one of this position's legal moves, as [`Position::legal_moves`] gives them; debug builds check it. The pieces it moves and takes are taken from the move, not looked up on the board, so any other move gives an unspecified position: possibly one that would fail the checks of [`Position::from_setup`], or whose board keeps a role on a square left empty, or holds a square in two role sets, when the move names a piece other than the one standing there. Use [`Position::play`] for a move not known legal.
    #[must_use]
    pub fn play_unchecked(&self, chess_move: Move) -> Position {
        debug_assert!(
            self.is_legal(chess_move),
            "{chess_move:?} is not legal in this position"
        );
        let mover = self.side_to_move();
        // The move never moves the king of the side that plays next.
        let next_king = self.board_reference().by_piece(Piece::new(!mover, Role::King)).first();
        let origin = chess_move.origin();
        let destination = chess_move.destination();
        let mut board = self.board();
        // The hash follows each piece taken off or put on, the side to move, and the rights lost.
        let mut zobrist = self.kept_zobrist() ^ WHITE_TO_MOVE;
        if let Some(victim) = chess_move.capture() {
            let taken = if chess_move.is_en_passant() {
                Square::new(destination.file(), origin.rank())
            } else {
                destination
            };
            let victim = Piece::new(!mover, victim);
            board.take_piece(taken, victim);
            zobrist ^= piece_key(victim, taken);
        }
        let piece = Piece::new(mover, chess_move.role());
        board.take_piece(origin, piece);
        zobrist ^= piece_key(piece, origin);
        if let Some(side) = chess_move.castling_side() {
            let (rook_origin, rook_destination) = rook_squares(side, origin.rank());
            let rook = Piece::new(mover, Role::Rook);
            board.take_piece(rook_origin, rook);
            board.put_piece(rook_destination, rook);
            zobrist ^= piece_key(rook, rook_origin) ^ piece_key(rook, rook_destination);
        }
        let arrived = Piece::new(mover, chess_move.promotion().unwrap_or(chess_move.role()));
        board.put_piece(destination, arrived);
        zobrist ^= piece_key(arrived, destination);
        let rights = rights_after(self.castling_rights(), origin, destination);
        zobrist ^= castling_change_key(self.castling_rights(), rights);

        let resets = chess_move.role() == Role::Pawn || chess_move.is_capture();
        let setup = Setup::from_fields(
            board,
            !mover,
            rights,
            passed_square(chess_move),
            if resets {
                0
            } else {
                self.halfmove_clock().saturating_add(1)
            },
            if mover == Color::Black {
                self.fullmove_number().saturating_add(1)
            } else {
                self.fullmove_number()
            },
        );
        match next_king {
            Some(king) => Position::from_valid_setup_and_king(setup, king, zobrist),
            None => Position::from_valid_setup_and_zobrist(setup, zobrist),
        }
    }
}

/// For each square, the castling rights a move from or to it keeps: all but those whose king or rook starts there.
const RIGHTS_KEPT: [CastlingRights; 64] = {
    let mut kept = [CastlingRights::ALL; 64];
    let mut index = 0;
    while index < CASTLING_SQUARES.len() {
        let (square, color, sides) = CASTLING_SQUARES[index];
        let mut side = 0;
        while side < sides.len() {
            kept[square.index() as usize].remove(color, sides[side]);
            side += 1;
        }
        index += 1;
    }
    kept
};

/// The castling rights left after a move from `origin` to `destination`: those whose king or rook stood on either square end.
fn rights_after(rights: CastlingRights, origin: Square, destination: Square) -> CastlingRights {
    rights
        .intersection(RIGHTS_KEPT[origin.index() as usize])
        .intersection(RIGHTS_KEPT[destination.index() as usize])
}

/// The squares a rook leaves and reaches when its king castles to `side` on `rank`.
const fn rook_squares(side: CastlingSide, rank: Rank) -> (Square, Square) {
    let (origin, destination) = match side {
        CastlingSide::King => (File::H, File::F),
        CastlingSide::Queen => (File::A, File::D),
    };
    (Square::new(origin, rank), Square::new(destination, rank))
}

/// The square a pawn passed over, when `chess_move` advances it two squares.
fn passed_square(chess_move: Move) -> Option<Square> {
    let origin = chess_move.origin();
    let destination = chess_move.destination();
    let two_squares = matches!(
        (origin.rank(), destination.rank()),
        (Rank::Second, Rank::Fourth) | (Rank::Seventh, Rank::Fifth)
    );
    (chess_move.role() == Role::Pawn && two_squares).then(|| {
        let passed = if origin.rank() == Rank::Second {
            Rank::Third
        } else {
            Rank::Sixth
        };
        Square::new(origin.file(), passed)
    })
}

#[cfg(test)]
mod tests {
    use core::num::NonZeroU32;

    use crate::random::Xorshift;
    use crate::{Move, Position, Role, Setup, Square, naive};

    fn position(fen: &str) -> Position {
        Position::from_fen(fen).expect(fen)
    }

    /// The legal move of `fen` from `origin` to `destination`, promoting to `promotion`.
    fn find(fen: &str, origin: Square, destination: Square, promotion: Option<Role>) -> Move {
        position(fen)
            .legal_moves()
            .iter()
            .find(|found| {
                found.origin() == origin && found.destination() == destination && found.promotion() == promotion
            })
            .unwrap_or_else(|| panic!("{origin}{destination} is not legal in {fen}"))
    }

    /// The FEN after playing the move from `origin` to `destination` in `fen`.
    fn after(fen: &str, origin: Square, destination: Square, promotion: Option<Role>) -> String {
        let chess_move = find(fen, origin, destination, promotion);
        position(fen).play(chess_move).unwrap().fen().to_string()
    }

    /// A piece moves, the side to move changes, the clock counts up and the fullmove number after Black's move (FIDE Laws, Articles 1.1, 3 and 9.3).
    #[test]
    fn a_quiet_move_changes_the_side_and_the_clocks() {
        let fen = "4k3/8/8/8/8/8/8/4K1N1 w - - 7 30";
        assert_eq!(
            after(fen, Square::G1, Square::F3, None),
            "4k3/8/8/8/8/5N2/8/4K3 b - - 8 30"
        );
        let black = "4k1n1/8/8/8/8/8/8/4K3 b - - 8 30";
        assert_eq!(
            after(black, Square::G8, Square::F6, None),
            "4k3/8/5n2/8/8/8/8/4K3 w - - 9 31"
        );
    }

    /// A capture and a pawn move set the halfmove clock back to 0 (FIDE Laws, Article 9.3).
    #[test]
    fn a_capture_or_a_pawn_move_resets_the_halfmove_clock() {
        assert_eq!(
            after("4k3/8/8/3p4/8/8/8/3RK3 w - - 12 40", Square::D1, Square::D5, None),
            "4k3/8/8/3R4/8/8/8/4K3 b - - 0 40"
        );
        assert_eq!(
            after("4k3/8/8/8/8/8/3P4/4K3 w - - 12 40", Square::D2, Square::D3, None),
            "4k3/8/8/8/8/3P4/8/4K3 b - - 0 40"
        );
    }

    /// A pawn reaching the last rank becomes a queen, a rook, a bishop or a knight, capturing or not (FIDE Laws, Article 3.7.5).
    #[test]
    fn a_pawn_promotes_to_the_role_chosen() {
        let fen = "r3k3/1P6/8/8/8/8/8/4K3 w - - 3 50";
        for (role, letter) in [
            (Role::Queen, 'Q'),
            (Role::Rook, 'R'),
            (Role::Bishop, 'B'),
            (Role::Knight, 'N'),
        ] {
            assert_eq!(
                after_promoting(fen, Square::B8, role),
                format!("r{letter}2k3/8/8/8/8/8/8/4K3 b - - 0 50")
            );
            assert_eq!(
                after_promoting(fen, Square::A8, role),
                format!("{letter}3k3/8/8/8/8/8/8/4K3 b - - 0 50")
            );
        }
        let black = "4k3/8/8/8/8/8/6p1/4K2R b K - 0 60";
        assert_eq!(
            after(black, Square::G2, Square::H1, Some(Role::Queen)),
            "4k3/8/8/8/8/8/8/4K2q w - - 0 61",
            "taking the rook on h1 ends White's kingside right"
        );
    }

    fn after_promoting(fen: &str, destination: Square, role: Role) -> String {
        after(fen, Square::B7, destination, Some(role))
    }

    /// Castling moves the king two squares and the rook over it, and ends both rights of that side (FIDE Laws, Articles 3.8.2 and 3.8.2.1).
    #[test]
    fn castling_moves_king_and_rook_and_ends_the_rights() {
        let white = "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 4 20";
        assert_eq!(
            after(white, Square::E1, Square::G1, None),
            "r3k2r/8/8/8/8/8/8/R4RK1 b kq - 5 20"
        );
        assert_eq!(
            after(white, Square::E1, Square::C1, None),
            "r3k2r/8/8/8/8/8/8/2KR3R b kq - 5 20"
        );
        let black = "r3k2r/8/8/8/8/8/8/R3K2R b KQkq - 4 20";
        assert_eq!(
            after(black, Square::E8, Square::G8, None),
            "r4rk1/8/8/8/8/8/8/R3K2R w KQ - 5 21"
        );
        assert_eq!(
            after(black, Square::E8, Square::C8, None),
            "2kr3r/8/8/8/8/8/8/R3K2R w KQ - 5 21"
        );
    }

    /// A castling right ends for good when its king or rook moves, or when the rook is taken on its square (FIDE Laws, Article 3.8.2.1).
    #[test]
    fn a_castling_right_ends_when_its_king_or_rook_moves_or_is_taken() {
        let fen = "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1";
        assert_eq!(
            after(fen, Square::E1, Square::F1, None),
            "r3k2r/8/8/8/8/8/8/R4K1R b kq - 1 1"
        );
        assert_eq!(
            after(fen, Square::H1, Square::G1, None),
            "r3k2r/8/8/8/8/8/8/R3K1R1 b Qkq - 1 1"
        );
        assert_eq!(
            after(fen, Square::A1, Square::B1, None),
            "r3k2r/8/8/8/8/8/8/1R2K2R b Kkq - 1 1"
        );
        assert_eq!(
            after(fen, Square::H1, Square::H8, None),
            "r3k2R/8/8/8/8/8/8/R3K3 b Qq - 0 1",
            "both rooks' rights end"
        );
        assert_eq!(
            after(fen, Square::A1, Square::A8, None),
            "R3k2r/8/8/8/8/8/8/4K2R b Kk - 0 1"
        );
        let black = "r3k2r/8/8/8/8/8/8/R3K2R b KQkq - 0 1";
        assert_eq!(
            after(black, Square::E8, Square::D8, None),
            "r2k3r/8/8/8/8/8/8/R3K2R w KQ - 1 2"
        );
        assert_eq!(
            after(black, Square::A8, Square::A1, None),
            "4k2r/8/8/8/8/8/8/r3K2R w Kk - 0 2"
        );
    }

    /// An advance of two squares sets the en passant square, whether or not a pawn can take there (PGN standard, section 16.1.3.4; decision 0002); any other move clears it.
    #[test]
    fn an_advance_of_two_squares_sets_the_en_passant_square() {
        assert_eq!(
            after("4k3/8/8/8/8/8/4P3/4K3 w - - 0 1", Square::E2, Square::E4, None),
            "4k3/8/8/8/4P3/8/8/4K3 b - e3 0 1"
        );
        assert_eq!(
            after("4k3/4p3/8/3P4/8/8/8/4K3 b - - 0 1", Square::E7, Square::E5, None),
            "4k3/8/8/3Pp3/8/8/8/4K3 w - e6 0 2"
        );
        assert_eq!(
            after("4k3/8/8/3Pp3/8/8/8/4K3 w - e6 0 2", Square::E1, Square::D1, None),
            "4k3/8/8/3Pp3/8/8/8/3K4 b - - 1 2"
        );
        assert_eq!(
            after("4k3/8/8/8/8/8/4P3/4K3 w - - 0 1", Square::E2, Square::E3, None),
            "4k3/8/8/8/8/4P3/8/4K3 b - - 0 1"
        );
    }

    /// En passant takes the pawn that passed, from the square beside the capturing pawn (FIDE Laws, Article 3.7.4.1).
    #[test]
    fn en_passant_removes_the_pawn_that_passed() {
        assert_eq!(
            after("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 2", Square::E5, Square::D6, None),
            "4k3/8/3P4/8/8/8/8/4K3 b - - 0 2"
        );
        assert_eq!(
            after("4k3/8/8/8/3Pp3/8/8/4K3 b - d3 0 1", Square::E4, Square::D3, None),
            "4k3/8/8/8/8/3p4/8/4K3 w - - 0 2"
        );
    }

    /// The clocks stop at their largest values instead of wrapping.
    #[test]
    fn the_clocks_stop_at_their_largest_values() {
        let play_king = |halfmoves: u32, fullmove: NonZeroU32| {
            let mut setup = Setup::from_fen("4k3/8/8/8/8/8/8/4K1N1 b - - 0 1").unwrap();
            setup.set_halfmove_clock(halfmoves);
            setup.set_fullmove_number(fullmove);
            let start = Position::from_setup(setup).unwrap();
            let next = start.play(start.legal_moves().get(0).unwrap()).unwrap();
            (next.halfmove_clock(), next.fullmove_number())
        };
        let below = NonZeroU32::new(u32::MAX - 1).unwrap();
        assert_eq!(play_king(u32::MAX - 1, below), (u32::MAX, NonZeroU32::MAX));
        assert_eq!(play_king(u32::MAX, NonZeroU32::MAX), (u32::MAX, NonZeroU32::MAX));
    }

    #[test]
    fn play_refuses_a_move_of_another_position() {
        let castling = find("4k3/8/8/8/8/8/8/4K2R w K - 0 1", Square::E1, Square::G1, None);
        let start = Position::starting();
        let error = start.play(castling).unwrap_err();
        assert_eq!(error.chess_move(), castling);
        assert_eq!(
            error.to_string(),
            "the move from e1 to g1 is not legal in this position"
        );
        let promotion = find(
            "4k3/1P6/8/8/8/8/8/4K3 w - - 0 1",
            Square::B7,
            Square::B8,
            Some(Role::Rook),
        );
        assert_eq!(
            start.play(promotion).unwrap_err().to_string(),
            "the move from b7 to b8 promoting to a rook is not legal in this position"
        );
        let capture = find("4k3/8/8/3p4/4P3/8/8/4K3 w - - 0 1", Square::E4, Square::D5, None);
        assert!(
            position("4k3/8/8/3b4/4P3/8/8/4K3 w - - 0 1").play(capture).is_err(),
            "the same squares, another capture"
        );
    }

    /// Along random games from the reference positions, every position played is the one built afresh from its setup: valid, its checkers and pins found again.
    #[test]
    fn every_position_played_is_the_one_built_from_its_setup() {
        let starts = [
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
            "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
        ];
        let mut generator = Xorshift::new(0x91A7_0000_0000_0011);
        let mut plies = 0;
        for _ in 0..400 {
            let mut current = position(starts[generator.below(starts.len())]);
            for _ in 0..200 {
                let moves = current.legal_moves();
                if moves.is_empty() {
                    break;
                }
                current = current.play(moves.get(generator.below(moves.len())).unwrap()).unwrap();
                assert_eq!(
                    Position::from_setup(current.into_setup()),
                    Ok(current),
                    "{}",
                    current.fen()
                );
                plies += 1;
            }
        }
        assert!(plies > 40_000, "{plies} plies played");
    }

    /// Along random games from the reference positions and from positions with promotions, castlings and en passant at hand, each position played is the setup the naive model works out square by square, clocks, rights and en passant square included.
    #[test]
    fn play_agrees_with_the_naive_model_along_random_games() {
        let starts = [
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
            "r3k2r/1P4P1/8/2pP4/8/8/1p4p1/R3K2R w KQkq c6 98 120",
            "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
        ];
        let mut generator = Xorshift::new(0x9A1F_E000_0000_0011);
        let (mut plies, mut special) = (0, 0);
        for _ in 0..600 {
            let mut current = position(starts[generator.below(starts.len())]);
            for _ in 0..150 {
                let moves = current.legal_moves();
                if moves.is_empty() {
                    break;
                }
                let chosen = moves.get(generator.below(moves.len())).unwrap();
                let expected = naive::play(
                    &current.into_setup(),
                    chosen.origin(),
                    chosen.destination(),
                    chosen.promotion(),
                );
                let next = current.play(chosen).unwrap();
                assert_eq!(next.into_setup(), expected, "{chosen:?} in {}", current.fen());
                special += usize::from(chosen.is_castling() || chosen.is_en_passant() || chosen.is_promotion());
                plies += 1;
                current = next;
            }
        }
        assert!(
            plies > 40_000 && special > 1_000,
            "{plies} plies, {special} castlings, en passant captures and promotions"
        );
    }
}
