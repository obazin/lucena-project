//! Positions: setups whose consistency holds from construction.
//!
//! A [`Setup`] holds any six fields; a [`Position`] holds only those the rules can play from, checked once when it is built, so that move generation can rely on them without checking again: one king a side, no pawn on a back rank, piece counts a game can reach, castling rights and an en passant square the board agrees with, the side not to move not in check, at most two checkers. Each refusal names the first check that failed, as a [`PositionError`].

use core::fmt::{self, Display, Formatter};
use core::hash::{Hash, Hasher};
use core::num::NonZeroU32;

use crate::attacks::{attackers, between, bishop_rays, knight_attacks, pawn_attacks, rook_rays};
use crate::zobrist::zobrist_without_en_passant;
use crate::{Bitboard, Board, CastlingRights, CastlingSide, Color, File, Material, Piece, Rank, Role, Setup, Square};

/// The two colours, in the order the checks look at them.
const COLORS: [Color; 2] = [Color::White, Color::Black];

/// A position of standard chess: a setup that has passed every check of [`Position::from_setup`].
///
/// It is small and `Copy`. Its fields are read with its own accessors, which mirror those of [`Setup`]; to change one, take the setup back with [`Position::into_setup`], change it, and build a position again.
///
/// ```
/// use lucena::{Color, Position, PositionError, Setup};
///
/// let position = Position::from_setup(Setup::starting())?;
/// assert_eq!(position, Position::starting());
/// assert_eq!(position.side_to_move(), Color::White);
///
/// let mut setup = Setup::starting();
/// setup.set_side_to_move(Color::Black);
/// let mut board = setup.board();
/// board.remove_piece(lucena::Square::E8);
/// setup.set_board(board);
/// assert_eq!(Position::from_setup(setup), Err(PositionError::MissingKing(Color::Black)));
/// # Ok::<(), PositionError>(())
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Position {
    setup: Setup,
    // The pieces giving check to the side to move, and the pieces of the side to move pinned to its king; both follow from the setup, kept so that move generation reads them instead of finding them again.
    checkers: Bitboard,
    pinned: Bitboard,
    // The Zobrist hash of the board, the castling rights and the side to move, without the en passant file, which `zobrist` adds when the capture is legal; computed once when the position is built, then updated by `play_unchecked` from the move.
    zobrist: u64,
}

impl Hash for Position {
    /// Feeds the setup alone, every field equality compares, leaving out the checkers, the pinned pieces and the kept Zobrist hash, which follow from it. The hasher's key then covers the whole board: positions built to share a Zobrist hash, whose keys are public, still hash apart. A program wanting a cheaper key uses [`Position::zobrist`].
    fn hash<State: Hasher>(&self, state: &mut State) {
        self.setup.hash(state);
    }
}

/// Why a setup is not a position: the first check that failed, the checks run in the order of the variants.
#[non_exhaustive]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum PositionError {
    /// This side has no king; White is checked first.
    MissingKing(Color),
    /// This side has more than one king.
    TooManyKings(Color),
    /// A pawn stands on rank 1 or rank 8, on this square, the lowest such.
    PawnOnBackRank(Square),
    /// This side has more than 16 pieces.
    TooManyPieces(Color),
    /// This side has more than 8 pawns.
    TooManyPawns(Color),
    /// This side has more pieces beyond its starting ones (a second queen, a third rook, bishop or knight) than pawns it could have promoted: 8 less its pawns.
    TooManyPromotedPieces(Color),
    /// A castling right whose king is not on e1 or e8, or whose rook is not on its corner.
    CastlingRights,
    /// The en passant square does not follow a two-square advance of the side not to move: not on rank 6 with White to move or rank 3 with Black to move, no pawn of the side not to move just past it, or it or the square the pawn came from occupied.
    EnPassantSquare,
    /// The side not to move is in check: its king could be captured.
    OpponentInCheck,
    /// More than two pieces give check to the side to move, which no move can lead to.
    TooManyCheckers,
}

impl Display for PositionError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let name = |color: &Color| if *color == Color::White { "White" } else { "Black" };
        match self {
            PositionError::MissingKing(color) => write!(formatter, "{} has no king", name(color)),
            PositionError::TooManyKings(color) => write!(formatter, "{} has more than one king", name(color)),
            PositionError::PawnOnBackRank(square) => write!(formatter, "a pawn stands on {square}, a back rank"),
            PositionError::TooManyPieces(color) => write!(formatter, "{} has more than 16 pieces", name(color)),
            PositionError::TooManyPawns(color) => write!(formatter, "{} has more than 8 pawns", name(color)),
            PositionError::TooManyPromotedPieces(color) => {
                write!(
                    formatter,
                    "{} has more promoted pieces than pawns it could have promoted",
                    name(color)
                )
            }
            PositionError::CastlingRights => {
                formatter.write_str("a castling right is held whose king or rook is not on its starting square")
            }
            PositionError::EnPassantSquare => formatter
                .write_str("the en passant square does not follow a two-square pawn advance of the side not to move"),
            PositionError::OpponentInCheck => formatter.write_str("the side not to move is in check"),
            PositionError::TooManyCheckers => formatter.write_str("more than two pieces give check"),
        }
    }
}

impl core::error::Error for PositionError {}

impl Position {
    /// The starting position of standard chess (FIDE Laws, Article 2.3).
    #[must_use]
    pub const fn starting() -> Position {
        let setup = Setup::starting();
        Position {
            setup,
            checkers: Bitboard::EMPTY,
            pinned: Bitboard::EMPTY,
            zobrist: zobrist_without_en_passant(setup.board_reference(), setup.castling_rights(), setup.side_to_move()),
        }
    }

    /// Builds a position from `setup`, checking it.
    ///
    /// The checks run in the order of [`PositionError`]'s variants, and the first that fails is returned. They bound what move generation relies on; they do not decide whether the position can be reached from the starting one. The en passant square is kept when it agrees with the board, whether or not a pawn can capture there.
    ///
    /// ```
    /// use lucena::{CastlingRights, Position, Setup};
    ///
    /// let mut setup = Setup::from_fen("4k3/8/8/8/8/8/8/4K3 w K - 0 1")?;
    /// assert!(Position::from_setup(setup).is_err(), "no rook stands on h1");
    ///
    /// setup.set_castling_rights(CastlingRights::NONE);
    /// let position = Position::from_setup(setup)?;
    /// assert_eq!(position.into_setup(), setup);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// The [`PositionError`] of the first failed check.
    pub fn from_setup(setup: Setup) -> Result<Position, PositionError> {
        validate(&setup)?;
        Ok(Position::from_valid_setup(setup))
    }

    /// The position of `setup`, which has passed the checks of [`Position::from_setup`], with its checkers and pinned pieces found and its hash computed.
    #[must_use]
    pub(crate) fn from_valid_setup(setup: Setup) -> Position {
        let zobrist =
            zobrist_without_en_passant(setup.board_reference(), setup.castling_rights(), setup.side_to_move());
        Position::from_valid_setup_and_zobrist(setup, zobrist)
    }

    /// The position of `setup`, which has passed the checks of [`Position::from_setup`], with its checkers and pinned pieces found, whose hash without the en passant file is `zobrist`.
    #[must_use]
    pub(crate) fn from_valid_setup_and_zobrist(setup: Setup, zobrist: u64) -> Position {
        let king = setup
            .board_reference()
            .by_piece(Piece::new(setup.side_to_move(), Role::King))
            .first();
        if let Some(king) = king {
            return Position::from_valid_setup_and_king(setup, king, zobrist);
        }
        debug_assert!(validate(&setup).is_ok(), "the setup passes every check");
        Position {
            setup,
            checkers: Bitboard::EMPTY,
            pinned: Bitboard::EMPTY,
            zobrist,
        }
    }

    /// Builds the position of a setup that passes every check of [`Position::from_setup`], whose side to move has its king on `king`, and whose hash without the en passant file is `zobrist`.
    #[must_use]
    pub(crate) fn from_valid_setup_and_king(setup: Setup, king: Square, zobrist: u64) -> Position {
        debug_assert!(validate(&setup).is_ok(), "the setup passes every check");
        debug_assert!(
            setup
                .board_reference()
                .by_piece(Piece::new(setup.side_to_move(), Role::King))
                .contains(king),
            "the king of the side to move stands on {king}"
        );
        debug_assert_eq!(
            zobrist,
            zobrist_without_en_passant(setup.board_reference(), setup.castling_rights(), setup.side_to_move()),
            "the hash is the setup's"
        );
        let (checkers, pinned) = checkers_and_pinned(setup.board_reference(), king, setup.side_to_move());
        Position {
            setup,
            checkers,
            pinned,
            zobrist,
        }
    }

    /// Builds a position from `setup` as [`Position::from_setup`] does, after dropping what the board contradicts: each castling right whose king or rook is not on its starting square, and an en passant square that does not follow a two-square advance of the side not to move.
    ///
    /// Programs often write rights that no longer hold, or an en passant square after any pawn move; this reads them as a player would. Nothing else is repaired.
    ///
    /// # Errors
    ///
    /// The [`PositionError`] of the first failed check other than the castling rights and the en passant square.
    ///
    /// ```
    /// use lucena::{CastlingRights, Position, Setup};
    ///
    /// let setup = Setup::from_fen("4k3/8/8/8/8/8/8/4K3 w KQkq - 0 1")?;
    /// assert!(Position::from_setup(setup).is_err());
    /// let position = Position::from_setup_lenient(setup)?;
    /// assert_eq!(position.castling_rights(), CastlingRights::NONE);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn from_setup_lenient(mut setup: Setup) -> Result<Position, PositionError> {
        let board = setup.board();
        let mut rights = setup.castling_rights();
        for (color, side) in invalid_castling_rights(&board) {
            rights.remove(color, side);
        }
        setup.set_castling_rights(rights);
        if setup
            .en_passant_square()
            .is_some_and(|square| !en_passant_square_holds(&setup, square))
        {
            let cleared = setup.set_en_passant_square(None);
            debug_assert!(cleared.is_ok(), "clearing the en passant square always succeeds");
        }
        Position::from_setup(setup)
    }

    /// The setup of the position, to change and build again, or to keep.
    #[must_use]
    pub const fn into_setup(self) -> Setup {
        self.setup
    }

    /// The pieces on the board.
    #[must_use]
    pub const fn board(&self) -> Board {
        self.setup.board()
    }

    /// The pieces on the board, borrowed, for the code that reads it many times without copying it.
    #[must_use]
    pub(crate) const fn board_reference(&self) -> &Board {
        self.setup.board_reference()
    }

    /// The side to move.
    #[must_use]
    pub const fn side_to_move(&self) -> Color {
        self.setup.side_to_move()
    }

    /// The castling rights still held, each with its king and rook on their starting squares.
    #[must_use]
    pub const fn castling_rights(&self) -> CastlingRights {
        self.setup.castling_rights()
    }

    /// The square a pawn passed over in a two-square advance on the last move, if there was one.
    #[must_use]
    pub const fn en_passant_square(&self) -> Option<Square> {
        self.setup.en_passant_square()
    }

    /// The halfmoves since the last capture or pawn move, for the fifty-move rule.
    #[must_use]
    pub const fn halfmove_clock(&self) -> u32 {
        self.setup.halfmove_clock()
    }

    /// The number of the move being played, starting at 1 and counted up after each move of Black.
    #[must_use]
    pub const fn fullmove_number(&self) -> NonZeroU32 {
        self.setup.fullmove_number()
    }

    /// The squares of the pieces giving check to the side to move: none, one, or two for a double check.
    ///
    /// ```
    /// use lucena::{Position, Square};
    ///
    /// let position = Position::from_fen("4k3/8/8/8/8/8/8/R3K1r1 w - - 0 1")?;
    /// assert!(position.is_check());
    /// assert_eq!(position.checkers().first(), Some(Square::G1));
    /// assert!(!Position::starting().is_check());
    /// # Ok::<(), lucena::FenError>(())
    /// ```
    #[must_use]
    pub const fn checkers(&self) -> Bitboard {
        self.checkers
    }

    /// Whether the side to move is in check (FIDE Laws, Article 3.9.1).
    #[must_use]
    pub const fn is_check(&self) -> bool {
        !self.checkers.is_empty()
    }

    /// The pieces of the side to move pinned to their king: each the only piece between its king and an opposing rook, bishop or queen on their line, so that leaving the line would expose the king.
    #[must_use]
    pub(crate) const fn pinned(&self) -> Bitboard {
        self.pinned
    }

    /// The Zobrist hash of the board, the castling rights and the side to move, kept with the position: [`Position::zobrist`] without the en passant file.
    #[must_use]
    pub(crate) const fn kept_zobrist(&self) -> u64 {
        self.zobrist
    }
}

/// The pieces of `!color` giving check to the king of `color` on `king`, and the pieces of `color` pinned to it, found together.
///
/// A knight or a pawn checks from the squares it attacks the king from. A rook, a bishop or a queen on one of the king's lines checks with nothing between them, and pins the one piece between them when it is the king's own (FIDE Laws, Article 3.9).
fn checkers_and_pinned(board: &Board, king: Square, color: Color) -> (Bitboard, Bitboard) {
    let opponents = board.by_color(!color);
    let queens = board.by_role(Role::Queen);
    let mut checkers = ((knight_attacks(king) & board.by_role(Role::Knight))
        | (pawn_attacks(color, king) & board.by_role(Role::Pawn)))
        & opponents;
    let snipers = ((rook_rays(king) & (board.by_role(Role::Rook) | queens))
        | (bishop_rays(king) & (board.by_role(Role::Bishop) | queens)))
        & opponents;
    let occupied = board.occupied();
    let mut pinned = Bitboard::EMPTY;
    for sniper in snipers {
        let blockers = between(king, sniper) & occupied;
        if blockers.is_empty() {
            checkers.insert(sniper);
        } else if blockers.count() == 1 && !(blockers & board.by_color(color)).is_empty() {
            pinned |= blockers;
        }
    }
    (checkers, pinned)
}

/// Runs the checks of [`Position::from_setup`] in order: the material, then the castling rights and the en passant square, then the checks.
fn validate(setup: &Setup) -> Result<(), PositionError> {
    validate_material(&setup.board())?;
    validate_rights(setup)?;
    validate_checks(setup)
}

/// Checks 1 to 6: the kings, the back ranks, and the counts of pieces, pawns and promoted pieces.
fn validate_material(board: &Board) -> Result<(), PositionError> {
    let material = board.material();
    for color in COLORS {
        if material.count(color, Role::King) == 0 {
            return Err(PositionError::MissingKing(color));
        }
    }
    for color in COLORS {
        if material.count(color, Role::King) > 1 {
            return Err(PositionError::TooManyKings(color));
        }
    }
    let back_ranks = Bitboard::from_rank(Rank::First) | Bitboard::from_rank(Rank::Eighth);
    if let Some(square) = (board.by_role(Role::Pawn) & back_ranks).first() {
        return Err(PositionError::PawnOnBackRank(square));
    }
    for color in COLORS {
        if board.by_color(color).count() > 16 {
            return Err(PositionError::TooManyPieces(color));
        }
    }
    for color in COLORS {
        if material.count(color, Role::Pawn) > 8 {
            return Err(PositionError::TooManyPawns(color));
        }
    }
    for color in COLORS {
        if promoted_pieces(material, color) + material.count(color, Role::Pawn) > 8 {
            return Err(PositionError::TooManyPromotedPieces(color));
        }
    }
    Ok(())
}

/// Checks 7 and 8: the castling rights and the en passant square against the board.
fn validate_rights(setup: &Setup) -> Result<(), PositionError> {
    if invalid_castling_rights(&setup.board()).any(|(color, side)| setup.castling_rights().contains(color, side)) {
        return Err(PositionError::CastlingRights);
    }
    if setup
        .en_passant_square()
        .is_some_and(|square| !en_passant_square_holds(setup, square))
    {
        return Err(PositionError::EnPassantSquare);
    }
    Ok(())
}

/// Checks 9 and 10: the side not to move not in check, at most two checkers of the side to move.
fn validate_checks(setup: &Setup) -> Result<(), PositionError> {
    let board = setup.board();
    let mover = setup.side_to_move();
    if let Some(king) = board.by_piece(Piece::new(!mover, Role::King)).first()
        && !attackers(&board, king, mover).is_empty()
    {
        return Err(PositionError::OpponentInCheck);
    }
    if let Some(king) = board.by_piece(Piece::new(mover, Role::King)).first()
        && attackers(&board, king, !mover).count() > 2
    {
        return Err(PositionError::TooManyCheckers);
    }
    Ok(())
}

/// The pieces of `color` beyond those it starts with, each of which a pawn must have been promoted to: queens beyond 1, rooks, bishops and knights beyond 2.
fn promoted_pieces(material: Material, color: Color) -> u8 {
    let beyond = |role: Role, starting: u8| material.count(color, role).saturating_sub(starting);
    beyond(Role::Queen, 1) + beyond(Role::Rook, 2) + beyond(Role::Bishop, 2) + beyond(Role::Knight, 2)
}

/// The four castling rights, each with the colour, the side and the file of its rook.
const CASTLING: [(Color, CastlingSide, File); 4] = [
    (Color::White, CastlingSide::King, File::H),
    (Color::White, CastlingSide::Queen, File::A),
    (Color::Black, CastlingSide::King, File::H),
    (Color::Black, CastlingSide::Queen, File::A),
];

/// The castling rights `board` contradicts: those whose king is not on its e-file square of its back rank, or whose rook is not on its corner (FIDE Laws, Article 3.8.2.1).
fn invalid_castling_rights(board: &Board) -> impl Iterator<Item = (Color, CastlingSide)> + use<'_> {
    CASTLING.into_iter().filter_map(move |(color, side, rook_file)| {
        let rank = if color == Color::White {
            Rank::First
        } else {
            Rank::Eighth
        };
        let king_home = board.piece_at(Square::new(File::E, rank)) == Some(Piece::new(color, Role::King));
        let rook_home = board.piece_at(Square::new(rook_file, rank)) == Some(Piece::new(color, Role::Rook));
        (!(king_home && rook_home)).then_some((color, side))
    })
}

/// Whether `square` follows a two-square advance of the side not to move: on its third rank, the pawn just past it, it and the square the pawn came from empty.
fn en_passant_square_holds(setup: &Setup, square: Square) -> bool {
    let board = setup.board();
    let advancer = !setup.side_to_move();
    let (rank, forward) = if advancer == Color::White {
        (Rank::Third, 1)
    } else {
        (Rank::Sixth, -1)
    };
    let pawn_past =
        square.offset(0, forward).and_then(|past| board.piece_at(past)) == Some(Piece::new(advancer, Role::Pawn));
    let origin_empty = square
        .offset(0, -forward)
        .is_some_and(|origin| board.piece_at(origin).is_none());
    square.rank() == rank && pawn_past && board.piece_at(square).is_none() && origin_empty
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::hash::{BuildHasher, RandomState};

    use super::{Position, PositionError};
    use crate::Bitboard;
    use crate::random::{Xorshift, random_setup};
    use crate::{CastlingRights, CastlingSide, Color, File, Piece, Rank, Role, Setup, Square, naive};

    /// A position is copied whole on every move: its size is pinned, so a growth is seen and justified.
    #[test]
    #[cfg(target_pointer_width = "64")]
    fn a_position_is_104_bytes() {
        assert_eq!(size_of::<Position>(), 104);
    }

    const COLORS: [Color; 2] = [Color::White, Color::Black];

    fn position(fen: &str) -> Result<Position, PositionError> {
        Position::from_setup(Setup::from_fen(fen).expect(fen))
    }

    /// The FENs of the PGN standard, section 16.1.4, and positions 1 and 3 to 6 of the Chess Programming Wiki, "Perft Results" (<https://www.chessprogramming.org/Perft_Results>): positions of real games and test suites, all playable.
    const REFERENCE_FENS: [&str; 10] = [
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1",
        "rnbqkbnr/pp1ppppp/8/2p5/4P3/8/PPPP1PPP/RNBQKBNR w KQkq c6 0 2",
        "rnbqkbnr/pp1ppppp/8/2p5/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2",
        "4k3/8/8/8/8/8/4P3/4K3 w - - 5 39",
        "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
        "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
        "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
        "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR b KQkq - 0 1",
    ];

    /// Position 2 of the same page, given without its counters.
    const KIWIPETE: &str = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq -";

    #[test]
    fn the_reference_positions_are_accepted_unchanged() {
        for fen in REFERENCE_FENS {
            let setup = Setup::from_fen(fen).unwrap();
            assert_eq!(
                Position::from_setup(setup).map(Position::into_setup),
                Ok(setup),
                "{fen}"
            );
        }
        let setup = Setup::from_fen_lenient(KIWIPETE).unwrap();
        assert_eq!(Position::from_setup(setup).map(Position::into_setup), Ok(setup));
    }

    #[test]
    fn the_starting_position_is_the_starting_setup() {
        assert_eq!(Position::from_setup(Setup::starting()), Ok(Position::starting()));
        assert_eq!(Position::starting().into_setup(), Setup::starting());
    }

    #[test]
    fn the_accessors_give_the_fields_of_the_setup() {
        let setup = Setup::from_fen("rnbqkbnr/pp1ppppp/8/2p5/4P3/8/PPPP1PPP/RNBQKBNR w Kq c6 3 2").unwrap();
        let position = Position::from_setup(setup).unwrap();
        assert_eq!(position.board(), setup.board());
        assert_eq!(position.side_to_move(), Color::White);
        assert_eq!(position.castling_rights(), setup.castling_rights());
        assert_eq!(position.en_passant_square(), Some(Square::C6));
        assert_eq!(position.halfmove_clock(), 3);
        assert_eq!(position.fullmove_number().get(), 2);
    }

    #[test]
    fn each_side_has_one_king() {
        assert_eq!(
            position("4k3/8/8/8/8/8/8/8 w - - 0 1"),
            Err(PositionError::MissingKing(Color::White))
        );
        assert_eq!(
            position("8/8/8/8/8/8/8/4K3 w - - 0 1"),
            Err(PositionError::MissingKing(Color::Black))
        );
        assert_eq!(
            position("8/8/8/8/8/8/8/8 w - - 0 1"),
            Err(PositionError::MissingKing(Color::White))
        );
        assert_eq!(
            position("4k3/8/8/8/8/8/8/3KK3 w - - 0 1"),
            Err(PositionError::TooManyKings(Color::White))
        );
        assert_eq!(
            position("3kk3/8/8/8/8/8/8/4K3 w - - 0 1"),
            Err(PositionError::TooManyKings(Color::Black))
        );
    }

    #[test]
    fn no_pawn_stands_on_a_back_rank() {
        assert_eq!(
            position("4k3/8/8/8/8/8/8/P3K3 w - - 0 1"),
            Err(PositionError::PawnOnBackRank(Square::A1))
        );
        assert_eq!(
            position("4k2P/8/8/8/8/8/8/4K3 w - - 0 1"),
            Err(PositionError::PawnOnBackRank(Square::H8))
        );
        assert_eq!(
            position("p3k3/8/8/8/8/8/8/4K3 w - - 0 1"),
            Err(PositionError::PawnOnBackRank(Square::A8))
        );
        assert_eq!(
            position("4k2p/8/8/8/8/8/8/4K2P w - - 0 1"),
            Err(PositionError::PawnOnBackRank(Square::H1))
        );
    }

    #[test]
    fn a_side_has_at_most_16_pieces_and_8_pawns() {
        assert_eq!(
            position("4k3/8/8/8/1Q6/PPPPPPPP/8/RNBQKBNR w - - 0 1"),
            Err(PositionError::TooManyPieces(Color::White))
        );
        assert_eq!(
            position("rnbqkbnr/8/pppppppp/1q6/8/8/8/4K3 w - - 0 1"),
            Err(PositionError::TooManyPieces(Color::Black))
        );
        assert_eq!(
            position("4k3/8/8/8/P7/PPPPPPPP/8/4K3 w - - 0 1"),
            Err(PositionError::TooManyPawns(Color::White))
        );
        assert_eq!(
            position("4k3/pppppppp/p7/8/8/8/8/4K3 w - - 0 1"),
            Err(PositionError::TooManyPawns(Color::Black))
        );
        assert!(position(REFERENCE_FENS[0]).is_ok(), "16 pieces and 8 pawns a side");
    }

    #[test]
    fn each_piece_beyond_the_starting_ones_needs_a_pawn_promoted() {
        assert!(
            position("7k/8/8/8/8/8/QQQ5/QQQQQQ1K b - - 0 1").is_ok(),
            "nine queens and no pawn"
        );
        assert_eq!(
            position("7k/8/8/8/8/Q7/QQQ5/QQQQQQ1K b - - 0 1"),
            Err(PositionError::TooManyPromotedPieces(Color::White))
        );
        assert_eq!(
            position("qqqqqq1k/qqq5/q7/8/8/8/8/7K w - - 0 1"),
            Err(PositionError::TooManyPromotedPieces(Color::Black))
        );
        assert!(
            position("4k3/8/8/8/R7/1PPPPPPP/8/R3K2R w - - 0 1").is_ok(),
            "three rooks and seven pawns"
        );
        assert_eq!(
            position("4k3/8/8/8/R7/PPPPPPPP/8/R3K2R w - - 0 1"),
            Err(PositionError::TooManyPromotedPieces(Color::White))
        );
        assert!(
            position("4k3/8/8/8/NNNBBB2/2PPPPPP/8/4K3 w - - 0 1").is_ok(),
            "a third knight and a third bishop, six pawns"
        );
        assert_eq!(
            position("4k3/8/8/8/NNNBBB2/1PPPPPPP/8/4K3 w - - 0 1"),
            Err(PositionError::TooManyPromotedPieces(Color::White))
        );
    }

    /// Each castling right needs its king and its rook on their starting squares (FIDE Laws, Article 3.8.2.1).
    #[test]
    fn a_castling_right_needs_its_king_and_its_rook_at_home() {
        let rights = [
            (Color::White, CastlingSide::King, Square::E1, Square::H1),
            (Color::White, CastlingSide::Queen, Square::E1, Square::A1),
            (Color::Black, CastlingSide::King, Square::E8, Square::H8),
            (Color::Black, CastlingSide::Queen, Square::E8, Square::A8),
        ];
        let home = Setup::from_fen("r3k2r/8/8/8/8/8/8/R3K2R w - - 0 1").unwrap();
        for (color, side, king, rook) in rights {
            let mut setup = home;
            let mut right = CastlingRights::NONE;
            right.insert(color, side);
            setup.set_castling_rights(right);
            assert!(Position::from_setup(setup).is_ok(), "{color:?} {side:?}");
            let mut without_rook = setup;
            let mut board = setup.board();
            board.remove_piece(rook);
            without_rook.set_board(board);
            assert_eq!(
                Position::from_setup(without_rook),
                Err(PositionError::CastlingRights),
                "{color:?} {side:?}"
            );
            let mut moved_king = setup;
            let mut board = setup.board();
            board.remove_piece(king);
            board.set_piece(king.offset(1, 0).unwrap(), Piece::new(color, Role::King));
            moved_king.set_board(board);
            assert_eq!(
                Position::from_setup(moved_king),
                Err(PositionError::CastlingRights),
                "{color:?} {side:?}"
            );
            let mut other_rook = setup;
            let mut board = setup.board();
            board.set_piece(rook, Piece::new(color, Role::Queen));
            other_rook.set_board(board);
            assert_eq!(
                Position::from_setup(other_rook),
                Err(PositionError::CastlingRights),
                "{color:?} {side:?}"
            );
        }
        assert_eq!(
            position("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1").map(|position| position.castling_rights()),
            Ok(CastlingRights::ALL)
        );
        assert_eq!(
            position("r3k2r/8/8/8/8/8/8/R3K2r w KQkq - 0 1"),
            Err(PositionError::CastlingRights)
        );
    }

    /// An en passant square follows a two-square advance of the side not to move: the pawn stands just past it, the square and the one the pawn came from are empty (PGN standard, section 16.1.3.4; FIDE Laws, Article 3.7.4.1).
    #[test]
    fn an_en_passant_square_is_consistent_with_the_advance_that_made_it() {
        assert_eq!(
            position("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1").map(|position| position.en_passant_square()),
            Ok(Some(Square::D6))
        );
        assert_eq!(
            position("4k3/8/8/8/3P4/8/8/4K3 b - d3 0 1").map(|position| position.en_passant_square()),
            Ok(Some(Square::D3))
        );
        assert_eq!(
            position("4k3/8/8/3p4/8/8/8/4K3 w - d6 0 1").map(|position| position.en_passant_square()),
            Ok(Some(Square::D6)),
            "kept with no pawn able to capture"
        );
        for fen in [
            "4k3/8/8/8/3Pp3/8/8/4K3 w - d3 0 1",
            "4k3/8/8/3pP3/8/8/8/4K3 b - d6 0 1",
            "4k3/8/8/8/8/8/8/4K3 w - d6 0 1",
            "4k3/8/8/3P4/8/8/8/4K3 w - d6 0 1",
            "4k3/8/8/3n4/8/8/8/4K3 w - d6 0 1",
            "4k3/8/3n4/3p4/8/8/8/4K3 w - d6 0 1",
            "4k3/3n4/8/3p4/8/8/8/4K3 w - d6 0 1",
            "4k3/8/8/8/3P4/3N4/8/4K3 b - d3 0 1",
            "4k3/8/8/8/3P4/8/3N4/4K3 b - d3 0 1",
        ] {
            assert_eq!(position(fen), Err(PositionError::EnPassantSquare), "{fen}");
        }
    }

    #[test]
    fn the_side_not_to_move_is_not_in_check() {
        assert_eq!(
            position("4k3/8/8/8/8/8/4R3/4K3 w - - 0 1"),
            Err(PositionError::OpponentInCheck)
        );
        assert_eq!(
            position("4k3/8/8/8/8/8/4r3/4K3 b - - 0 1"),
            Err(PositionError::OpponentInCheck)
        );
        assert!(position("4k3/8/8/8/8/8/4R3/4K3 b - - 0 1").is_ok());
        assert!(position("4k3/8/8/8/8/8/4r3/4K3 w - - 0 1").is_ok());
    }

    #[test]
    fn at_most_two_pieces_give_check() {
        assert!(position("4k3/8/8/1B6/8/8/4R3/4K3 b - - 0 1").is_ok(), "a double check");
        assert_eq!(
            position("4k3/8/3N4/1B6/8/8/4R3/4K3 b - - 0 1"),
            Err(PositionError::TooManyCheckers)
        );
        assert_eq!(
            position("4k3/4r3/8/8/1b6/3n4/8/4K3 w - - 0 1"),
            Err(PositionError::TooManyCheckers)
        );
    }

    #[test]
    fn the_first_failed_check_is_reported() {
        assert_eq!(
            position("P7/8/8/8/8/8/8/4K3 w - - 0 1"),
            Err(PositionError::MissingKing(Color::Black))
        );
        assert_eq!(
            position("4k3/8/8/8/8/8/4R3/R3K3 w Q - 0 1"),
            Err(PositionError::OpponentInCheck)
        );
        assert_eq!(
            position("4k3/8/8/8/8/8/4R3/4K3 w Q - 0 1"),
            Err(PositionError::CastlingRights)
        );
        assert_eq!(
            position("4k3/8/8/8/8/8/4R3/4K3 w - e6 0 1"),
            Err(PositionError::EnPassantSquare)
        );
        assert_eq!(
            position("4k3/8/8/8/8/PPPPPPPP/P3R3/4K3 w Q - 0 1"),
            Err(PositionError::TooManyPawns(Color::White))
        );
    }

    /// The verdict on `setup`, recomputed from the board read square by square and attacks walked step by step, in the order the checks run.
    fn naive_verdict(setup: &Setup) -> Result<(), PositionError> {
        let board = setup.board();
        let count = |color: Color, role: Option<Role>| {
            Square::ALL
                .into_iter()
                .filter(|&square| {
                    board
                        .piece_at(square)
                        .is_some_and(|piece| piece.color() == color && role.is_none_or(|role| piece.role() == role))
                })
                .count()
        };
        for color in COLORS {
            if count(color, Some(Role::King)) == 0 {
                return Err(PositionError::MissingKing(color));
            }
        }
        for color in COLORS {
            if count(color, Some(Role::King)) > 1 {
                return Err(PositionError::TooManyKings(color));
            }
        }
        let back_rank_pawn = Square::ALL.into_iter().find(|&square| {
            matches!(square.rank(), Rank::First | Rank::Eighth)
                && board.piece_at(square).is_some_and(|piece| piece.role() == Role::Pawn)
        });
        if let Some(square) = back_rank_pawn {
            return Err(PositionError::PawnOnBackRank(square));
        }
        for color in COLORS {
            if count(color, None) > 16 {
                return Err(PositionError::TooManyPieces(color));
            }
        }
        for color in COLORS {
            if count(color, Some(Role::Pawn)) > 8 {
                return Err(PositionError::TooManyPawns(color));
            }
        }
        for color in COLORS {
            let beyond = |role: Role, usual: usize| count(color, Some(role)).saturating_sub(usual);
            let extra =
                beyond(Role::Queen, 1) + beyond(Role::Rook, 2) + beyond(Role::Bishop, 2) + beyond(Role::Knight, 2);
            if extra + count(color, Some(Role::Pawn)) > 8 {
                return Err(PositionError::TooManyPromotedPieces(color));
            }
        }
        for color in COLORS {
            let rank = if color == Color::White {
                Rank::First
            } else {
                Rank::Eighth
            };
            for (side, rook_file) in [(CastlingSide::King, File::H), (CastlingSide::Queen, File::A)] {
                let at_home = board.piece_at(Square::new(File::E, rank)) == Some(Piece::new(color, Role::King))
                    && board.piece_at(Square::new(rook_file, rank)) == Some(Piece::new(color, Role::Rook));
                if setup.castling_rights().contains(color, side) && !at_home {
                    return Err(PositionError::CastlingRights);
                }
            }
        }
        let mover = setup.side_to_move();
        if let Some(square) = setup.en_passant_square() {
            let (rank, pawn_rank, origin_rank) = if mover == Color::White {
                (Rank::Sixth, Rank::Fifth, Rank::Seventh)
            } else {
                (Rank::Third, Rank::Fourth, Rank::Second)
            };
            let file = square.file();
            let consistent = square.rank() == rank
                && board.piece_at(Square::new(file, pawn_rank)) == Some(Piece::new(!mover, Role::Pawn))
                && board.piece_at(square).is_none()
                && board.piece_at(Square::new(file, origin_rank)).is_none();
            if !consistent {
                return Err(PositionError::EnPassantSquare);
            }
        }
        let king_of = |color: Color| {
            Square::ALL
                .into_iter()
                .find(|&square| board.piece_at(square) == Some(Piece::new(color, Role::King)))
                .unwrap()
        };
        if !naive::attackers(&board, king_of(!mover), mover).is_empty() {
            return Err(PositionError::OpponentInCheck);
        }
        if naive::attackers(&board, king_of(mover), !mover).len() > 2 {
            return Err(PositionError::TooManyCheckers);
        }
        Ok(())
    }

    /// Random setups from a fixed seed: each verdict agrees with the naive one, and every variant is met.
    #[test]
    fn validation_agrees_with_the_checks_done_naively() {
        let mut generator = Xorshift::new(0x9051_7104_0000_0007);
        let mut accepted = 0;
        let mut errors = Vec::new();
        for _ in 0..20_000 {
            let setup = random_setup(&mut generator);
            let verdict = Position::from_setup(setup);
            assert_eq!(verdict.map(|_| ()), naive_verdict(&setup), "{}", setup.fen());
            match verdict {
                Ok(position) => {
                    accepted += 1;
                    assert_eq!(position.into_setup(), setup);
                }
                Err(error) => {
                    let kind = core::mem::discriminant(&error);
                    if !errors.iter().any(|known| core::mem::discriminant(known) == kind) {
                        errors.push(error);
                    }
                }
            }
        }
        assert!(accepted > 1_000, "{accepted} accepted");
        assert_eq!(errors.len(), 10, "every kind of error is met: {errors:?}");
    }

    fn lenient(fen: &str) -> Result<Position, PositionError> {
        Position::from_setup_lenient(Setup::from_fen(fen).unwrap())
    }

    #[test]
    fn the_lenient_build_drops_each_castling_right_the_board_contradicts() {
        let cases = [
            ("r3k2r/8/8/8/8/8/8/R3K3 w KQkq - 0 1", Color::White, CastlingSide::King),
            ("r3k2r/8/8/8/8/8/8/4K2R w KQkq - 0 1", Color::White, CastlingSide::Queen),
            ("r3k3/8/8/8/8/8/8/R3K2R w KQkq - 0 1", Color::Black, CastlingSide::King),
            ("4k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1", Color::Black, CastlingSide::Queen),
        ];
        for (fen, color, side) in cases {
            let mut expected = CastlingRights::ALL;
            expected.remove(color, side);
            assert_eq!(
                lenient(fen).map(|position| position.castling_rights()),
                Ok(expected),
                "{fen}"
            );
            assert_eq!(position(fen), Err(PositionError::CastlingRights), "{fen}");
        }
        let mut black_only = CastlingRights::ALL;
        black_only.remove(Color::White, CastlingSide::King);
        black_only.remove(Color::White, CastlingSide::Queen);
        let moved_king = lenient("r3k2r/8/8/8/8/8/8/R4K1R w KQkq - 0 1").map(|position| position.castling_rights());
        assert_eq!(moved_king, Ok(black_only));
    }

    #[test]
    fn the_lenient_build_drops_an_en_passant_square_the_board_contradicts() {
        for fen in [
            "4k3/8/8/3pP3/8/8/8/4K3 b - d6 0 1",
            "4k3/8/8/8/8/8/8/4K3 w - d6 0 1",
            "4k3/8/3n4/3p4/8/8/8/4K3 w - d6 0 1",
            "4k3/3n4/8/3p4/8/8/8/4K3 w - d6 0 1",
        ] {
            assert_eq!(
                lenient(fen).map(|position| position.en_passant_square()),
                Ok(None),
                "{fen}"
            );
            assert_eq!(position(fen), Err(PositionError::EnPassantSquare), "{fen}");
        }
        let kept = lenient("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1").map(|position| position.en_passant_square());
        assert_eq!(kept, Ok(Some(Square::D6)));
    }

    #[test]
    fn the_lenient_build_repairs_nothing_else() {
        assert_eq!(
            lenient("r3k2r/8/8/8/8/8/8/R7 w KQkq - 0 1"),
            Err(PositionError::MissingKing(Color::White))
        );
        assert_eq!(
            lenient("4k3/8/8/8/8/8/4R3/R3K3 w Q - 0 1"),
            Err(PositionError::OpponentInCheck)
        );
        assert_eq!(
            lenient("4k3/8/8/8/8/8/4R3/4K3 w Q d6 0 1"),
            Err(PositionError::OpponentInCheck)
        );
        for fen in REFERENCE_FENS {
            assert_eq!(lenient(fen), position(fen), "{fen}");
        }
    }

    /// On random setups the lenient build only ever removes castling rights and the en passant square, gives what the strict build gives when that succeeds, and gives a position the strict build accepts.
    #[test]
    fn the_lenient_build_agrees_with_the_strict_one() {
        let mut generator = Xorshift::new(0x1E21_E470_0000_0007);
        let mut repaired = 0;
        for _ in 0..20_000 {
            let setup = random_setup(&mut generator);
            let strict = Position::from_setup(setup);
            match Position::from_setup_lenient(setup) {
                Ok(position) => {
                    let mut kept = position.into_setup();
                    assert_eq!(Position::from_setup(kept), Ok(position));
                    if strict.is_err() {
                        repaired += 1;
                    }
                    kept.set_castling_rights(setup.castling_rights());
                    kept.set_en_passant_square(setup.en_passant_square()).unwrap();
                    assert_eq!(kept, setup, "only the rights and the en passant square change");
                    for (color, side) in [
                        (Color::White, CastlingSide::King),
                        (Color::White, CastlingSide::Queen),
                        (Color::Black, CastlingSide::King),
                        (Color::Black, CastlingSide::Queen),
                    ] {
                        assert!(
                            !position.castling_rights().contains(color, side)
                                || setup.castling_rights().contains(color, side)
                        );
                    }
                    assert!(
                        position.en_passant_square().is_none()
                            || position.en_passant_square() == setup.en_passant_square()
                    );
                }
                Err(error) => {
                    assert!(
                        !matches!(error, PositionError::CastlingRights | PositionError::EnPassantSquare),
                        "{error:?}"
                    );
                    assert!(strict.is_err());
                }
            }
            if let Ok(position) = strict {
                assert_eq!(Position::from_setup_lenient(setup), Ok(position));
            }
        }
        assert!(repaired > 100, "{repaired} repaired");
    }

    #[test]
    fn an_en_passant_square_on_an_edge_file_is_checked_like_any_other() {
        let kept = |fen: &str| position(fen).map(|position| position.en_passant_square());
        assert_eq!(kept("4k3/8/8/pP6/8/8/8/4K3 w - a6 0 1"), Ok(Some(Square::A6)));
        assert_eq!(kept("4k3/8/8/6Pp/8/8/8/4K3 w - h6 0 1"), Ok(Some(Square::H6)));
        assert_eq!(kept("4k3/8/8/8/P7/8/8/4K3 b - a3 0 1"), Ok(Some(Square::A3)));
        assert_eq!(kept("4k3/8/8/8/7P/8/8/4K3 b - h3 0 1"), Ok(Some(Square::H3)));
        assert_eq!(
            position("4k3/8/8/8/7p/8/8/4K3 b - h3 0 1"),
            Err(PositionError::EnPassantSquare)
        );
        assert_eq!(
            position("4k3/8/8/P7/8/8/8/4K3 w - a6 0 1"),
            Err(PositionError::EnPassantSquare)
        );
    }

    #[test]
    fn a_pawn_gives_check_diagonally_forward_only() {
        assert!(
            position("4k3/5P2/8/8/8/8/4R3/4K3 b - - 0 1").is_ok(),
            "a double check with a pawn"
        );
        assert_eq!(
            position("4k3/5P2/3N4/8/8/8/4R3/4K3 b - - 0 1"),
            Err(PositionError::TooManyCheckers)
        );
        assert!(
            position("8/8/3P4/4k3/8/8/8/4K3 w - - 0 1").is_ok(),
            "a pawn does not attack backwards"
        );
        assert_eq!(
            position("8/8/8/4k3/3P4/8/8/4K3 w - - 0 1"),
            Err(PositionError::OpponentInCheck)
        );
        assert_eq!(
            position("4k3/8/8/8/8/8/5p2/4K3 b - - 0 1"),
            Err(PositionError::OpponentInCheck)
        );
        assert!(
            position("4k3/8/8/8/8/8/4p3/4K3 b - - 0 1").is_ok(),
            "a pawn does not attack straight ahead"
        );
    }

    #[test]
    fn kings_side_by_side_leave_the_side_not_to_move_in_check() {
        assert_eq!(
            position("8/8/8/8/8/8/4k3/4K3 w - - 0 1"),
            Err(PositionError::OpponentInCheck)
        );
        assert_eq!(
            position("8/8/8/8/8/8/4k3/4K3 b - - 0 1"),
            Err(PositionError::OpponentInCheck)
        );
    }

    #[test]
    fn each_check_comes_before_the_next() {
        assert_eq!(
            position("P3k3/8/8/8/8/8/8/3KK3 w - - 0 1"),
            Err(PositionError::TooManyKings(Color::White))
        );
        assert_eq!(
            position("4k3/8/8/8/P7/PPPPPPPP/8/RNBQKBNR w - - 0 1"),
            Err(PositionError::TooManyPieces(Color::White))
        );
        assert_eq!(
            position("4k3/8/8/8/P7/PPPPPPPP/8/3QK1Q1 w - - 0 1"),
            Err(PositionError::TooManyPawns(Color::White))
        );
        assert_eq!(
            position("4k3/8/8/8/8/8/8/4K3 w K e6 0 1"),
            Err(PositionError::CastlingRights)
        );
    }

    #[test]
    fn the_lenient_build_drops_the_rights_and_the_en_passant_square_together() {
        let fen = "r3k2r/8/8/8/8/8/8/4K3 w KQkq e3 0 1";
        let mut expected = Setup::from_fen("r3k2r/8/8/8/8/8/8/4K3 w kq - 0 1").unwrap();
        assert_eq!(lenient(fen).map(Position::into_setup), Ok(expected));
        expected.set_side_to_move(Color::Black);
        assert_ne!(lenient(fen).map(Position::into_setup), Ok(expected));
    }

    /// The checkers of the side to move: the pieces whose moves reach its king (FIDE Laws, Article 3.9.1).
    #[test]
    fn the_checkers_are_the_pieces_attacking_the_king_of_the_side_to_move() {
        let checkers = |fen: &str| position(fen).unwrap().checkers();
        assert_eq!(Position::starting().checkers(), Bitboard::EMPTY);
        assert!(!Position::starting().is_check());
        assert_eq!(checkers("4k3/8/8/8/8/8/8/R3K1r1 w - - 0 1"), Bitboard::from(Square::G1));
        assert_eq!(checkers("4k3/8/8/8/8/8/3p4/4K3 w - - 0 1"), Bitboard::from(Square::D2));
        assert_eq!(checkers("4k3/8/8/8/8/5n2/8/4K3 w - - 0 1"), Bitboard::from(Square::F3));
        assert_eq!(
            checkers("4k3/5P2/8/8/8/8/4R3/4K3 b - - 0 1"),
            Bitboard::from(Square::F7) | Bitboard::from(Square::E2),
            "a double check"
        );
        assert_eq!(
            checkers("4k3/8/8/8/1b6/8/3P4/4K3 w - - 0 1"),
            Bitboard::EMPTY,
            "a blocked bishop gives no check"
        );
        assert!(position("4k3/8/8/8/8/8/8/R3K1r1 w - - 0 1").unwrap().is_check());
    }

    /// A pinned piece stands alone between its king and an opposing slider on their line.
    #[test]
    fn a_piece_alone_between_its_king_and_a_slider_is_pinned() {
        let pinned = |fen: &str| position(fen).unwrap().pinned();
        assert_eq!(
            pinned("4k3/8/8/8/8/8/8/rN2K3 w - - 0 1"),
            Bitboard::from(Square::B1),
            "on a rank"
        );
        assert_eq!(
            pinned("4r1k1/8/8/8/8/8/4B3/4K3 w - - 0 1"),
            Bitboard::from(Square::E2),
            "on a file"
        );
        assert_eq!(
            pinned("4k3/8/8/b7/8/2P5/8/4K3 w - - 0 1"),
            Bitboard::from(Square::C3),
            "on a diagonal"
        );
        assert_eq!(
            pinned("4k3/8/8/q7/8/8/3P4/4K3 w - - 0 1"),
            Bitboard::from(Square::D2),
            "by a queen"
        );
        assert_eq!(
            pinned("4k3/8/8/8/8/8/8/rNN1K3 w - - 0 1"),
            Bitboard::EMPTY,
            "two pieces between"
        );
        assert_eq!(
            pinned("4k3/8/8/8/8/8/8/rnN1K3 w - - 0 1"),
            Bitboard::EMPTY,
            "an opposing piece between"
        );
        assert_eq!(
            pinned("4k3/8/8/8/8/8/8/nN2K3 w - - 0 1"),
            Bitboard::EMPTY,
            "a knight pins nothing"
        );
        assert_eq!(
            pinned("4k3/4n3/8/8/8/8/8/4R1K1 b - - 0 1"),
            Bitboard::from(Square::E7),
            "the side to move is Black"
        );
        assert_eq!(
            pinned("1k6/8/8/8/8/8/8/rN2K2R b - - 0 1"),
            Bitboard::EMPTY,
            "only the side to move's pieces"
        );
    }

    /// On random positions the checkers are the naive attackers of the king, and a piece is pinned exactly when taking it off lets a slider attack its king.
    #[test]
    fn the_checkers_and_the_pins_agree_with_the_naive_answers() {
        let mut generator = Xorshift::new(0xC4EC_4E25_0000_0010);
        let mut positions = 0;
        let mut pins = 0;
        while positions < 6_000 {
            let Ok(position) = Position::from_setup_lenient(random_setup(&mut generator)) else {
                continue;
            };
            positions += 1;
            let board = position.board();
            let mover = position.side_to_move();
            let king = board.by_piece(Piece::new(mover, Role::King)).first().unwrap();
            let attackers = naive::attackers(&board, king, !mover);
            assert_eq!(
                position.checkers(),
                attackers.iter().copied().collect(),
                "{}",
                position.fen()
            );
            for square in board.by_color(mover).without(king) {
                let mut without = board;
                without.remove_piece(square);
                let exposed = naive::attackers(&without, king, !mover).into_iter().any(|attacker| {
                    !attackers.contains(&attacker)
                        && matches!(
                            without.piece_at(attacker).unwrap().role(),
                            Role::Bishop | Role::Rook | Role::Queen
                        )
                });
                assert_eq!(
                    position.pinned().contains(square),
                    exposed,
                    "{square} in {}",
                    position.fen()
                );
                pins += usize::from(exposed);
            }
        }
        assert!(pins > 200, "{pins} pins met");
    }

    /// Rust's `Hash` of a position is its setup's: every field equality compares reaches the hasher, under its key.
    #[test]
    fn rusts_hash_of_a_position_is_its_setups() {
        let hasher = RandomState::new();
        for fen in REFERENCE_FENS {
            let position = position(fen).unwrap();
            assert_eq!(
                hasher.hash_one(position),
                hasher.hash_one(position.into_setup()),
                "{fen}"
            );
        }
    }

    /// Positions that differ only in their clocks or in an en passant square no pawn can take on are not equal, though their Zobrist hashes are, and Rust's hasher tells them apart.
    #[test]
    fn positions_differing_only_in_their_clocks_or_en_passant_square_hash_apart() {
        let hasher = RandomState::new();
        let first = position("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1").unwrap();
        for other in [
            "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 2",
            "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 1 1",
        ] {
            assert_ne!(
                hasher.hash_one(first),
                hasher.hash_one(position(other).unwrap()),
                "{other}"
            );
        }
        let without = position("4k3/8/8/3p4/8/8/8/4K3 w - - 0 1").unwrap();
        let with = position("4k3/8/8/3p4/8/8/8/4K3 w - d6 0 1").unwrap();
        assert_eq!(with.zobrist(), without.zobrist());
        assert_ne!(hasher.hash_one(with), hasher.hash_one(without));
    }

    /// Positions differing only in their clocks are not equal: a set keeps them apart, and one copy of each.
    #[test]
    fn a_set_of_positions_keeps_those_differing_only_in_their_clocks_apart() {
        let mut positions = HashSet::new();
        assert!(positions.insert(position("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1").unwrap()));
        assert!(positions.insert(position("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 12 40").unwrap()));
        assert!(!positions.insert(position("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1").unwrap()));
        assert_eq!(positions.len(), 2);
    }
}
