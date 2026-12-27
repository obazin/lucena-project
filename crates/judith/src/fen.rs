//! FEN: the text form of a setup (PGN standard, section 16.1), read and written.
//!
//! FEN is how positions travel between chess programs: one line of six fields, the placement of the pieces, the side to move, the castling rights, the en passant square, the halfmove clock and the fullmove number. judith writes it exactly as the standard describes, so the text of a setup can be stored and compared; [`Position::fen_with_legal_en_passant`] departs from it, on the en passant square alone.

use core::fmt::{self, Display, Formatter, Write};
use core::num::NonZeroU32;

use crate::{Board, CastlingRights, CastlingSide, Color, File, Piece, Position, PositionError, Rank, Setup, Square};

impl Setup {
    /// The setup written as FEN: the six fields of the PGN standard, section 16.1.3, separated by single spaces.
    ///
    /// The en passant square is written whenever the setup holds one, as the standard has it after every two-square pawn advance (section 16.1.3.4). Every setup writes a FEN that [`Setup::from_fen`] reads back equal. The result borrows nothing and writes without allocating; `to_string` gives it as a `String`.
    ///
    /// ```
    /// use judith::{Color, Setup, Square};
    ///
    /// let mut setup = Setup::starting();
    /// assert_eq!(setup.fen().to_string(), "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");
    ///
    /// let mut board = setup.board();
    /// board.remove_piece(Square::E2);
    /// board.set_piece(Square::E4, judith::Piece::new(Color::White, judith::Role::Pawn));
    /// setup.set_board(board);
    /// setup.set_side_to_move(Color::Black);
    /// setup.set_en_passant_square(Some(Square::E3))?;
    /// assert_eq!(setup.fen().to_string(), "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1");
    /// # Ok::<(), judith::FenSyntaxError>(())
    /// ```
    #[must_use]
    pub fn fen(&self) -> impl Display + use<> {
        FenWriter(*self)
    }
}

/// A setup written as FEN, from [`Setup::fen`].
struct FenWriter(Setup);

impl Display for FenWriter {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write_position_fields(&self.0, formatter)?;
        write!(formatter, " {} {}", self.0.halfmove_clock(), self.0.fullmove_number())
    }
}

/// Writes the four fields FEN and EPD share: the placement, the side to move, the castling rights and the en passant square.
pub(crate) fn write_position_fields(setup: &Setup, formatter: &mut Formatter<'_>) -> fmt::Result {
    write_placement(&setup.board(), formatter)?;
    formatter.write_str(match setup.side_to_move() {
        Color::White => " w ",
        Color::Black => " b ",
    })?;
    setup.castling_rights().write_fen(formatter)?;
    match setup.en_passant_square() {
        Some(square) => write!(formatter, " {square}"),
        None => formatter.write_str(" -"),
    }
}

/// Writes the placement (section 16.1.3.1): the ranks from 8 to 1, separated by `/`, each from file a to file h, a piece as its FEN letter and a run of empty squares as its length.
fn write_placement(board: &Board, formatter: &mut Formatter<'_>) -> fmt::Result {
    for (written, rank) in Rank::ALL.into_iter().rev().enumerate() {
        if written > 0 {
            formatter.write_char('/')?;
        }
        let mut empty: u8 = 0;
        for file in File::ALL {
            match board.piece_at(Square::new(file, rank)) {
                Some(piece) => {
                    if empty > 0 {
                        formatter.write_char(char::from(b'0' + empty))?;
                        empty = 0;
                    }
                    formatter.write_char(piece.fen_letter())?;
                }
                None => empty += 1,
            }
        }
        if empty > 0 {
            formatter.write_char(char::from(b'0' + empty))?;
        }
    }
    Ok(())
}

/// Why a text is not a FEN: the first field found wrong, the fields checked in their order (PGN standard, section 16.1.3). A setter of [`Setup`] returns it too, for a value FEN cannot write.
#[non_exhaustive]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum FenSyntaxError {
    /// Not six fields (four to six when read leniently).
    FieldCount,
    /// Whitespace other than one space between fields: before the first field, after the last, two in a row, or a tab, line break, vertical tab or form feed. Only the strict reader returns it.
    Whitespace,
    /// The placement does not hold eight ranks separated by `/`.
    RankCount,
    /// This rank of the placement covers fewer or more than eight squares.
    RankLength(Rank),
    /// The placement holds a character that is neither a piece letter nor a digit from 1 to 8.
    PieceCharacter,
    /// The placement holds two digits in a row, where one digit gives a run of empty squares.
    AdjacentDigits,
    /// The side to move is neither `w` nor `b`.
    SideToMove,
    /// The castling rights are neither `-` nor letters of `KQkq`, each at most once and in that order.
    CastlingRights,
    /// The en passant square is neither `-` nor a square of rank 3 or 6.
    EnPassantSquare,
    /// The halfmove clock is not a number of decimal digits from 0 to 4294967295.
    HalfmoveClock,
    /// The fullmove number is not a number of decimal digits from 1 to 4294967295.
    FullmoveNumber,
}

impl Display for FenSyntaxError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            FenSyntaxError::FieldCount => formatter.write_str(
                "a FEN has six fields, placement, side to move, castling rights, en passant square, halfmove clock and fullmove number; the lenient reader accepts it without one or both counters",
            ),
            FenSyntaxError::Whitespace => {
                formatter.write_str("the fields of a FEN are separated by single spaces, with none before or after")
            }
            FenSyntaxError::RankCount => formatter.write_str("the placement of a FEN holds eight ranks separated by '/'"),
            FenSyntaxError::RankLength(rank) => {
                write!(formatter, "rank {} of the placement does not cover eight squares", rank.digit())
            }
            FenSyntaxError::PieceCharacter => formatter.write_str(
                "the placement holds a character that is neither a piece letter (PNBRQK, pnbrqk) nor a digit from 1 to 8",
            ),
            FenSyntaxError::AdjacentDigits => {
                formatter.write_str("the placement holds two digits in a row; a run of empty squares is one digit")
            }
            FenSyntaxError::SideToMove => formatter.write_str("the side to move is 'w' or 'b'"),
            FenSyntaxError::CastlingRights => formatter
                .write_str("the castling rights are '-' or letters of KQkq, each at most once and in that order"),
            FenSyntaxError::EnPassantSquare => {
                formatter.write_str("the en passant square is '-' or a square of rank 3 or 6, such as e3")
            }
            FenSyntaxError::HalfmoveClock => formatter.write_str("the halfmove clock is a number from 0 to 4294967295"),
            FenSyntaxError::FullmoveNumber => formatter.write_str("the fullmove number is a number from 1 to 4294967295"),
        }
    }
}

impl core::error::Error for FenSyntaxError {}

impl Setup {
    /// Reads a FEN as the PGN standard writes it (section 16.1): six fields separated by single spaces, nothing before or after.
    ///
    /// The fields are checked in order and the first one found wrong is returned. Only the syntax is checked: a setup with no king, or with castling rights its board contradicts, is read; building a position from it checks the rest.
    ///
    /// # Errors
    ///
    /// The [`FenSyntaxError`] of the first wrong field.
    ///
    /// ```
    /// use judith::{Color, FenSyntaxError, Setup, Square};
    ///
    /// let setup = Setup::from_fen("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1")?;
    /// assert_eq!(setup.side_to_move(), Color::Black);
    /// assert_eq!(setup.en_passant_square(), Some(Square::E3));
    /// assert_eq!(setup.fen().to_string(), "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1");
    ///
    /// assert_eq!(Setup::from_fen("8/8/8/8/8/8/8/8 w KQkq - 0"), Err(FenSyntaxError::FieldCount));
    /// # Ok::<(), FenSyntaxError>(())
    /// ```
    pub fn from_fen(fen: &str) -> Result<Setup, FenSyntaxError> {
        let text = fen.as_bytes();
        let irregular = |byte: &u8| (byte.is_ascii_whitespace() || *byte == 0x0B) && *byte != b' ';
        let doubled = text.windows(2).any(|pair| pair == b"  ");
        let at_an_end =
            text.first().is_some_and(u8::is_ascii_whitespace) || text.last().is_some_and(u8::is_ascii_whitespace);
        if doubled || at_an_end || text.iter().any(irregular) {
            return Err(FenSyntaxError::Whitespace);
        }
        let (fields, count) = split_fields(text, |byte| byte == b' ', false)?;
        if count != 6 {
            return Err(FenSyntaxError::FieldCount);
        }
        let mut setup = read_position_fields([fields[0], fields[1], fields[2], fields[3]])?;
        setup.set_halfmove_clock(read_number(fields[4]).ok_or(FenSyntaxError::HalfmoveClock)?);
        let fullmove = read_number(fields[5]).and_then(NonZeroU32::new);
        setup.set_fullmove_number(fullmove.ok_or(FenSyntaxError::FullmoveNumber)?);
        Ok(setup)
    }

    /// Reads a FEN as the strict reader does, accepting also what programs commonly write instead:
    ///
    /// - spaces and tabs, any number of them, before, between and after the fields (a line break is not skipped);
    /// - four or five fields, a missing halfmove clock read as 0 and a missing fullmove number as 1;
    /// - a fullmove number of 0, read as 1.
    ///
    /// Everything else is read as [`Setup::from_fen`] reads it. Castling rights and an en passant square the board contradicts are dropped when a position is built leniently from the setup, not here.
    ///
    /// # Errors
    ///
    /// The [`FenSyntaxError`] of the first wrong field, or `FieldCount` for fewer than four or more than six fields.
    ///
    /// ```
    /// use judith::Setup;
    ///
    /// let setup = Setup::from_fen_lenient("  8/8/8/8/8/8/8/8\tb  -  - ")?;
    /// assert_eq!(setup.fen().to_string(), "8/8/8/8/8/8/8/8 b - - 0 1");
    /// # Ok::<(), judith::FenSyntaxError>(())
    /// ```
    pub fn from_fen_lenient(fen: &str) -> Result<Setup, FenSyntaxError> {
        let (fields, count) = split_fields(fen.as_bytes(), |byte| byte == b' ' || byte == b'\t', true)?;
        if count < 4 {
            return Err(FenSyntaxError::FieldCount);
        }
        let mut setup = read_position_fields([fields[0], fields[1], fields[2], fields[3]])?;
        if count >= 5 {
            setup.set_halfmove_clock(read_number(fields[4]).ok_or(FenSyntaxError::HalfmoveClock)?);
        }
        if count == 6 {
            let fullmove = read_number(fields[5]).ok_or(FenSyntaxError::FullmoveNumber)?;
            setup.set_fullmove_number(NonZeroU32::new(fullmove).unwrap_or(NonZeroU32::MIN));
        }
        Ok(setup)
    }
}

/// Splits `text` into at most six fields at the bytes `separator` accepts, skipping empty fields when `skip_empty`; gives the fields and their count, or `FieldCount` past six.
fn split_fields(
    text: &[u8],
    separator: impl Fn(u8) -> bool,
    skip_empty: bool,
) -> Result<([&[u8]; 6], usize), FenSyntaxError> {
    let mut fields = [&text[..0]; 6];
    let mut count = 0;
    for field in text
        .split(|byte| separator(*byte))
        .filter(|field| !skip_empty || !field.is_empty())
    {
        let slot = fields.get_mut(count).ok_or(FenSyntaxError::FieldCount)?;
        *slot = field;
        count += 1;
    }
    Ok((fields, count))
}

/// Reads the four fields FEN and EPD share, in order: the placement, the side to move, the castling rights and the en passant square. The counters are left at 0 and 1.
pub(crate) fn read_position_fields(fields: [&[u8]; 4]) -> Result<Setup, FenSyntaxError> {
    let [placement, side, castling, en_passant] = fields;
    let mut setup = Setup::starting();
    setup.set_board(read_placement(placement)?);
    setup.set_side_to_move(match side {
        b"w" => Color::White,
        b"b" => Color::Black,
        _ => return Err(FenSyntaxError::SideToMove),
    });
    setup.set_castling_rights(read_castling_rights(castling).ok_or(FenSyntaxError::CastlingRights)?);
    setup.set_en_passant_square(read_en_passant_square(en_passant)?)?;
    Ok(setup)
}

/// Reads the placement (section 16.1.3.1): eight ranks from 8 to 1 separated by `/`, each covering its eight squares with piece letters and digits.
fn read_placement(field: &[u8]) -> Result<Board, FenSyntaxError> {
    let mut board = Board::empty();
    let mut ranks = Rank::ALL.into_iter().rev();
    for text in field.split(|byte| *byte == b'/') {
        let rank = ranks.next().ok_or(FenSyntaxError::RankCount)?;
        let mut files = File::ALL.into_iter();
        let mut after_digit = false;
        for &byte in text {
            if let b'1'..=b'8' = byte {
                if after_digit {
                    return Err(FenSyntaxError::AdjacentDigits);
                }
                after_digit = true;
                for _ in b'1'..=byte {
                    files.next().ok_or(FenSyntaxError::RankLength(rank))?;
                }
            } else {
                let piece = Piece::from_fen_letter(char::from(byte)).ok_or(FenSyntaxError::PieceCharacter)?;
                after_digit = false;
                let file = files.next().ok_or(FenSyntaxError::RankLength(rank))?;
                board.set_piece(Square::new(file, rank), piece);
            }
        }
        if files.next().is_some() {
            return Err(FenSyntaxError::RankLength(rank));
        }
    }
    if ranks.next().is_some() {
        return Err(FenSyntaxError::RankCount);
    }
    Ok(board)
}

/// Reads the castling rights (section 16.1.3.3): `-`, or letters of `KQkq` in that order, each at most once.
fn read_castling_rights(field: &[u8]) -> Option<CastlingRights> {
    if field == b"-" {
        return Some(CastlingRights::NONE);
    }
    let letters = [
        (b'K', Color::White, CastlingSide::King),
        (b'Q', Color::White, CastlingSide::Queen),
        (b'k', Color::Black, CastlingSide::King),
        (b'q', Color::Black, CastlingSide::Queen),
    ];
    let mut rights = CastlingRights::NONE;
    let mut remaining = letters.as_slice();
    for &byte in field {
        let place = remaining.iter().position(|(letter, _, _)| *letter == byte)?;
        let (_, color, side) = remaining[place];
        rights.insert(color, side);
        remaining = &remaining[place + 1..];
    }
    (!field.is_empty()).then_some(rights)
}

/// Reads the en passant square (section 16.1.3.4): `-` for none, else a file letter and the digit 3 or 6.
fn read_en_passant_square(field: &[u8]) -> Result<Option<Square>, FenSyntaxError> {
    let square = match *field {
        [b'-'] => return Ok(None),
        [file, rank @ (b'3' | b'6')] => File::from_letter(char::from(file))
            .map(|file| Square::new(file, if rank == b'3' { Rank::Third } else { Rank::Sixth })),
        _ => None,
    };
    square.map(Some).ok_or(FenSyntaxError::EnPassantSquare)
}

/// Reads a counter: one or more decimal digits, no sign, within `u32`.
pub(crate) fn read_number(field: &[u8]) -> Option<u32> {
    if field.is_empty() {
        return None;
    }
    field.iter().try_fold(0_u32, |number, &byte| {
        let digit = byte.checked_sub(b'0').filter(|digit| *digit <= 9)?;
        number.checked_mul(10)?.checked_add(u32::from(digit))
    })
}

/// Why a FEN gives no position: its text is not a FEN, or the setup it holds is not a position the rules can play from. The details are its [`source`](core::error::Error::source).
#[non_exhaustive]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum FenError {
    /// The text is not a FEN.
    Syntax(FenSyntaxError),
    /// The text is a FEN, but its setup is not a position.
    Position(PositionError),
}

impl Display for FenError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            FenError::Syntax(_) => "the text is not a FEN",
            FenError::Position(_) => "the FEN is not a position the rules can play from",
        })
    }
}

impl core::error::Error for FenError {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            FenError::Syntax(error) => Some(error),
            FenError::Position(error) => Some(error),
        }
    }
}

impl From<FenSyntaxError> for FenError {
    fn from(error: FenSyntaxError) -> FenError {
        FenError::Syntax(error)
    }
}

impl From<PositionError> for FenError {
    fn from(error: PositionError) -> FenError {
        FenError::Position(error)
    }
}

impl Position {
    /// Reads a position from a FEN: [`Setup::from_fen`], then [`Position::from_setup`].
    ///
    /// # Errors
    ///
    /// [`FenError::Syntax`] when the text is not a FEN, [`FenError::Position`] when its setup is not a position.
    ///
    /// ```
    /// use judith::{Color, FenError, Position, PositionError, Square};
    ///
    /// let position = Position::from_fen("rnbqkbnr/pp1ppppp/8/2p5/4P3/8/PPPP1PPP/RNBQKBNR w KQkq c6 0 2")?;
    /// assert_eq!(position.side_to_move(), Color::White);
    /// assert_eq!(position.en_passant_square(), Some(Square::C6));
    /// assert_eq!(position.fen().to_string(), "rnbqkbnr/pp1ppppp/8/2p5/4P3/8/PPPP1PPP/RNBQKBNR w KQkq c6 0 2");
    ///
    /// let no_white_king = Position::from_fen("4k3/8/8/8/8/8/8/8 w - - 0 1");
    /// assert_eq!(no_white_king, Err(FenError::Position(PositionError::MissingKing(Color::White))));
    /// # Ok::<(), FenError>(())
    /// ```
    pub fn from_fen(fen: &str) -> Result<Position, FenError> {
        Ok(Position::from_setup(Setup::from_fen(fen)?)?)
    }

    /// Reads a position from a FEN leniently: [`Setup::from_fen_lenient`], then [`Position::from_setup_lenient`].
    ///
    /// # Errors
    ///
    /// [`FenError::Syntax`] when the text is not a FEN even leniently, [`FenError::Position`] when its setup is not a position once the contradicted castling rights and en passant square are dropped.
    ///
    /// ```
    /// use judith::Position;
    ///
    /// let position = Position::from_fen_lenient("4k3/8/8/8/8/8/8/4K3 w KQkq -")?;
    /// assert_eq!(position.fen().to_string(), "4k3/8/8/8/8/8/8/4K3 w - - 0 1");
    /// # Ok::<(), judith::FenError>(())
    /// ```
    pub fn from_fen_lenient(fen: &str) -> Result<Position, FenError> {
        Ok(Position::from_setup_lenient(Setup::from_fen_lenient(fen)?)?)
    }

    /// The position as a FEN, as [`Setup::fen`] writes it; [`Position::from_fen`] reads it back equal.
    #[must_use]
    pub fn fen(&self) -> impl Display + use<> {
        self.into_setup().fen()
    }

    /// The position as a FEN with its en passant square only when a pawn of the side to move can take there legally ([`Position::legal_en_passant_square`]), and `-` otherwise (decision 0013). The other fields are as [`Position::fen`] writes them.
    ///
    /// The PGN standard writes the square after every advance of two squares (section 16.1.3.4), as [`Position::fen`] does; this text departs from it, so that two positions apart only by an en passant square no pawn can use are written the same. [`Position::from_fen`] reads it back to the position, less such a square: its legal moves and its Zobrist hash are the same.
    ///
    /// ```
    /// use judith::Position;
    ///
    /// let no_capturer = Position::from_fen("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1")?;
    /// assert_eq!(no_capturer.fen().to_string(), "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1");
    /// assert_eq!(
    ///     no_capturer.fen_with_legal_en_passant().to_string(),
    ///     "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1"
    /// );
    ///
    /// let capturer = Position::from_fen("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 2")?;
    /// assert_eq!(capturer.fen_with_legal_en_passant().to_string(), "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 2");
    /// # Ok::<(), judith::FenError>(())
    /// ```
    #[must_use]
    pub fn fen_with_legal_en_passant(&self) -> impl Display + use<> {
        self.setup_with_legal_en_passant().fen()
    }

    /// The setup of the position, its en passant square cleared unless a pawn of the side to move can take there legally.
    pub(crate) fn setup_with_legal_en_passant(&self) -> Setup {
        let mut setup = self.into_setup();
        if self.legal_en_passant_square().is_none() {
            let cleared = setup.set_en_passant_square(None);
            debug_assert!(cleared.is_ok(), "clearing the en passant square always succeeds");
        }
        setup
    }
}

#[cfg(test)]
mod tests {
    use core::num::NonZeroU32;

    use super::{FenError, FenSyntaxError};
    use crate::random::Xorshift;
    use crate::{
        Board, CastlingRights, CastlingSide, Color, Piece, Position, PositionError, Rank, Role, Setup, Square,
    };

    /// `setup` after the piece on `from` moves to `to`.
    fn moved(mut setup: Setup, from: Square, to: Square) -> Setup {
        let mut board = setup.board();
        if let Some(piece) = board.remove_piece(from) {
            board.set_piece(to, piece);
        }
        setup.set_board(board);
        setup
    }

    fn counters(mut setup: Setup, halfmoves: u32, fullmove: u32) -> Setup {
        setup.set_halfmove_clock(halfmoves);
        setup.set_fullmove_number(NonZeroU32::new(fullmove).unwrap_or(NonZeroU32::MAX));
        setup
    }

    fn turn(mut setup: Setup, color: Color, en_passant: Option<Square>) -> Setup {
        setup.set_side_to_move(color);
        assert_eq!(setup.set_en_passant_square(en_passant), Ok(()));
        setup
    }

    /// The five examples of the PGN standard, section 16.1.4, each with the setup it describes, built from the moves the standard names: the starting position, after 1. e4, after 1... c5, after 2. Nf3, and "two kings on their home squares and a white pawn on e2 (White to move) with thirty eight full moves played with five halfmoves since the last pawn move or capture".
    fn standard_examples() -> [(Setup, &'static str); 5] {
        let starting = Setup::starting();
        let after_king_pawn = turn(moved(starting, Square::E2, Square::E4), Color::Black, Some(Square::E3));
        let after_sicilian = counters(
            turn(
                moved(after_king_pawn, Square::C7, Square::C5),
                Color::White,
                Some(Square::C6),
            ),
            0,
            2,
        );
        let after_knight = counters(
            turn(moved(after_sicilian, Square::G1, Square::F3), Color::Black, None),
            1,
            2,
        );
        let mut kings = Board::empty();
        kings.set_piece(Square::E8, Piece::new(Color::Black, Role::King));
        kings.set_piece(Square::E2, Piece::new(Color::White, Role::Pawn));
        kings.set_piece(Square::E1, Piece::new(Color::White, Role::King));
        let mut kings_and_pawn = counters(starting, 5, 39);
        kings_and_pawn.set_board(kings);
        kings_and_pawn.set_castling_rights(CastlingRights::NONE);
        [
            (starting, "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"),
            (
                after_king_pawn,
                "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1",
            ),
            (
                after_sicilian,
                "rnbqkbnr/pp1ppppp/8/2p5/4P3/8/PPPP1PPP/RNBQKBNR w KQkq c6 0 2",
            ),
            (
                after_knight,
                "rnbqkbnr/pp1ppppp/8/2p5/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2",
            ),
            (kings_and_pawn, "4k3/8/8/8/8/8/4P3/4K3 w - - 5 39"),
        ]
    }

    #[test]
    fn the_examples_of_the_standard_are_written_as_it_gives_them() {
        for (setup, fen) in standard_examples() {
            assert_eq!(setup.fen().to_string(), fen);
        }
    }

    #[test]
    fn an_empty_board_is_eight_empty_ranks() {
        let mut setup = Setup::starting();
        setup.set_board(Board::empty());
        assert_eq!(setup.fen().to_string(), "8/8/8/8/8/8/8/8 w KQkq - 0 1");
    }

    #[test]
    fn the_counters_are_written_in_full() {
        let setup = counters(Setup::starting(), u32::MAX, u32::MAX);
        assert!(setup.fen().to_string().ends_with(" 4294967295 4294967295"));
    }

    /// Positions 1 to 6 of the Chess Programming Wiki, "Perft Results" (<https://www.chessprogramming.org/Perft_Results>), as the page gives them; Position 2 is given there without its two counters.
    const PERFT_POSITIONS: [&str; 6] = [
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq -",
        "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
        "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
        "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
        "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
    ];

    const STARTING: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

    /// The valid FENs of the tests: the standard's five, then the wiki's positions that have their counters.
    fn valid_fens() -> Vec<&'static str> {
        let mut fens: Vec<&str> = standard_examples().into_iter().map(|(_, fen)| fen).collect();
        fens.extend(PERFT_POSITIONS.into_iter().filter(|fen| fen.split(' ').count() == 6));
        fens
    }

    fn rejected(fen: &str) -> Option<FenSyntaxError> {
        Setup::from_fen(fen).err()
    }

    #[test]
    fn the_examples_of_the_standard_are_read_into_the_setups_they_describe() {
        for (setup, fen) in standard_examples() {
            assert_eq!(Setup::from_fen(fen), Ok(setup), "{fen}");
        }
    }

    #[test]
    fn the_perft_positions_are_read_and_written_back_byte_for_byte() {
        for fen in valid_fens() {
            let setup = Setup::from_fen(fen);
            assert_eq!(setup.map(|setup| setup.fen().to_string()), Ok(fen.to_owned()));
        }
        assert_eq!(rejected(PERFT_POSITIONS[1]), Some(FenSyntaxError::FieldCount));
    }

    #[test]
    fn a_fen_has_six_fields() {
        assert_eq!(rejected(""), Some(FenSyntaxError::FieldCount));
        assert_eq!(
            rejected("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0"),
            Some(FenSyntaxError::FieldCount)
        );
        assert_eq!(
            rejected("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1 1"),
            Some(FenSyntaxError::FieldCount)
        );
    }

    #[test]
    fn fields_are_separated_by_single_spaces_and_nothing_else() {
        for fen in [
            " rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1 ",
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w  KQkq - 0 1",
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR\tw KQkq - 0 1",
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1\n",
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1\r\n",
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR\x0Bw KQkq - 0 1",
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR\x0Cw KQkq - 0 1",
        ] {
            assert_eq!(rejected(fen), Some(FenSyntaxError::Whitespace), "{fen:?}");
        }
    }

    #[test]
    fn the_placement_has_eight_ranks() {
        assert_eq!(
            rejected("rnbqkbnr/pppppppp/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"),
            Some(FenSyntaxError::RankCount)
        );
        assert_eq!(
            rejected("rnbqkbnr/pppppppp/8/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"),
            Some(FenSyntaxError::RankCount)
        );
    }

    #[test]
    fn each_rank_covers_eight_squares() {
        let cases = [
            ("rnbqkbnr/ppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1", Rank::Seventh),
            (
                "rnbqkbnrr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
                Rank::Eighth,
            ),
            ("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBN1R w KQkq - 0 1", Rank::First),
            ("rnbqkbnr/pppppppp/7/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1", Rank::Sixth),
            ("rnbqkbnr/pppppppp//8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1", Rank::Sixth),
            ("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/ w KQkq - 0 1", Rank::First),
            ("rnbqkbnr/pppppppp/p8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1", Rank::Sixth),
        ];
        for (fen, rank) in cases {
            assert_eq!(rejected(fen), Some(FenSyntaxError::RankLength(rank)), "{fen}");
        }
    }

    #[test]
    fn the_placement_holds_piece_letters_and_digits_from_1_to_8() {
        for placement in ["rnbqkbnx", "rnbqkbn0", "9", "rnbqkbné", "rnbqkbn♔", "rnbq kbnr"] {
            let fen = format!("{placement}/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");
            let expected = if placement.contains(' ') {
                FenSyntaxError::FieldCount
            } else {
                FenSyntaxError::PieceCharacter
            };
            assert_eq!(rejected(&fen), Some(expected), "{fen}");
        }
    }

    #[test]
    fn a_run_of_empty_squares_is_one_digit() {
        assert_eq!(
            rejected("rnbqkbnr/pppppppp/44/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"),
            Some(FenSyntaxError::AdjacentDigits)
        );
        assert_eq!(
            rejected("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQK11R w KQkq - 0 1"),
            Some(FenSyntaxError::AdjacentDigits)
        );
    }

    /// `STARTING` with its field of index `index` replaced by `value`.
    fn with_field(index: usize, value: &str) -> String {
        let mut fields: Vec<&str> = STARTING.split(' ').collect();
        fields[index] = value;
        fields.join(" ")
    }

    #[test]
    fn the_side_to_move_is_w_or_b() {
        for side in ["W", "B", "x", "white", "ww", "é"] {
            assert_eq!(
                rejected(&with_field(1, side)),
                Some(FenSyntaxError::SideToMove),
                "{side}"
            );
        }
    }

    #[test]
    fn castling_rights_are_a_dash_or_kqkq_in_order_each_at_most_once() {
        for rights in ["QK", "kK", "KK", "KQkqK", "x", "-K", "K-", "--", "KQkq-", "é"] {
            assert_eq!(
                rejected(&with_field(2, rights)),
                Some(FenSyntaxError::CastlingRights),
                "{rights}"
            );
        }
        for rights in [
            "-", "K", "Q", "k", "q", "Kk", "Qq", "KQ", "kq", "Kq", "Qk", "KQk", "Qkq", "KQkq",
        ] {
            assert!(Setup::from_fen(&with_field(2, rights)).is_ok(), "{rights}");
        }
    }

    #[test]
    fn the_en_passant_square_is_a_dash_or_a_square_of_rank_3_or_6() {
        for square in ["e4", "e9", "i3", "E3", "e", "e33", "--", "3e", "é3"] {
            assert_eq!(
                rejected(&with_field(3, square)),
                Some(FenSyntaxError::EnPassantSquare),
                "{square}"
            );
        }
        for (text, square) in [("a3", Square::A3), ("h6", Square::H6), ("e3", Square::E3)] {
            let setup = Setup::from_fen(&with_field(3, text)).map(|setup| setup.en_passant_square());
            assert_eq!(setup, Ok(Some(square)), "{text}");
        }
    }

    #[test]
    fn the_halfmove_clock_is_a_decimal_number_within_u32() {
        for clock in ["-1", "+1", "x", "4294967296", "1.5", "1e3", "٣"] {
            assert_eq!(
                rejected(&with_field(4, clock)),
                Some(FenSyntaxError::HalfmoveClock),
                "{clock}"
            );
        }
        let clock = Setup::from_fen(&with_field(4, "4294967295")).map(|setup| setup.halfmove_clock());
        assert_eq!(clock, Ok(u32::MAX));
        let clock = Setup::from_fen(&with_field(4, "007")).map(|setup| setup.halfmove_clock());
        assert_eq!(clock, Ok(7));
    }

    #[test]
    fn the_fullmove_number_is_a_positive_decimal_number_within_u32() {
        for number in ["0", "-1", "+1", "x", "4294967296", "00"] {
            assert_eq!(
                rejected(&with_field(5, number)),
                Some(FenSyntaxError::FullmoveNumber),
                "{number}"
            );
        }
        let number = Setup::from_fen(&with_field(5, "4294967295")).map(|setup| setup.fullmove_number().get());
        assert_eq!(number, Ok(u32::MAX));
    }

    #[test]
    fn the_first_wrong_field_is_reported() {
        assert_eq!(
            rejected("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR x Kx e9 a b"),
            Some(FenSyntaxError::SideToMove)
        );
        assert_eq!(
            rejected("rnbqkbnx/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR x KQkq - 0 1"),
            Some(FenSyntaxError::PieceCharacter)
        );
        assert_eq!(
            rejected("rnbqkbnx/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0"),
            Some(FenSyntaxError::FieldCount)
        );
    }

    /// Hostile input returns an error; none of it panics or slices a character.
    #[test]
    fn broken_and_hostile_input_is_refused() {
        for fen in valid_fens() {
            for end in 0..fen.len() {
                let prefix = &fen[..end];
                // A prefix that cuts the last number short, as "5 3" of "5 39", is itself a valid FEN.
                assert!(
                    Setup::from_fen(prefix).is_err() || prefix.split(' ').count() == 6,
                    "{prefix:?}"
                );
            }
            for index in 0..fen.len() {
                for replacement in ["é", "♔"] {
                    let broken = format!("{}{replacement}{}", &fen[..index], &fen[index + 1..]);
                    assert!(Setup::from_fen(&broken).is_err(), "{broken:?}");
                }
            }
        }
        let mebibyte = 1 << 20;
        assert_eq!(rejected(&"8/".repeat(mebibyte / 2)), Some(FenSyntaxError::FieldCount));
        let ranks = format!("{} w - - 0 1", "8/".repeat(mebibyte / 2));
        assert_eq!(rejected(&ranks), Some(FenSyntaxError::RankCount));
        assert_eq!(
            rejected(&format!("{STARTING}{}", " ".repeat(mebibyte))),
            Some(FenSyntaxError::Whitespace)
        );
        let long_rank = format!("{}/8/8/8/8/8/8/8 w - - 0 1", "p".repeat(mebibyte));
        assert_eq!(rejected(&long_rank), Some(FenSyntaxError::RankLength(Rank::Eighth)));
        assert_eq!(
            rejected(&with_field(4, &"9".repeat(mebibyte))),
            Some(FenSyntaxError::HalfmoveClock)
        );
    }

    /// Random setups, an en passant square tried on any square, come back from their FEN as they were.
    #[test]
    fn a_written_setup_reads_back_as_it_was() {
        let pieces: Vec<Piece> = [Color::White, Color::Black]
            .into_iter()
            .flat_map(|color| Role::ALL.map(|role| Piece::new(color, role)))
            .collect();
        let rights: Vec<(Color, CastlingSide)> = [Color::White, Color::Black]
            .into_iter()
            .flat_map(|color| [CastlingSide::King, CastlingSide::Queen].map(|side| (color, side)))
            .collect();
        let mut generator = Xorshift::new(0xFE1D_5EED_0000_0006);
        for _ in 0..1_000 {
            let mut setup = Setup::starting();
            let mut board = Board::empty();
            for square in Square::ALL {
                if generator.below(3) == 0 {
                    board.set_piece(square, pieces[generator.below(pieces.len())]);
                }
            }
            setup.set_board(board);
            setup.set_side_to_move(if generator.below(2) == 0 {
                Color::White
            } else {
                Color::Black
            });
            let mut castling = CastlingRights::NONE;
            for &(color, side) in &rights {
                if generator.below(2) == 0 {
                    castling.insert(color, side);
                }
            }
            setup.set_castling_rights(castling);
            // Any square is tried; the setter keeps only one of rank 3 or 6, so the setup always writes a readable FEN.
            let square = Square::ALL[generator.below(64)];
            let _refused_off_rank_3_or_6 = setup.set_en_passant_square((generator.below(4) > 0).then_some(square));
            setup.set_halfmove_clock(u32::try_from(generator.next() >> 32).unwrap_or(0));
            setup.set_fullmove_number(
                NonZeroU32::new(u32::try_from(generator.next() >> 32).unwrap_or(1)).unwrap_or(NonZeroU32::MIN),
            );
            let fen = setup.fen().to_string();
            assert_eq!(Setup::from_fen(&fen), Ok(setup), "{fen}");
        }
    }

    #[test]
    fn each_error_says_what_its_field_must_hold() {
        assert_eq!(
            FenSyntaxError::RankLength(Rank::Seventh).to_string(),
            "rank 7 of the placement does not cover eight squares"
        );
        assert_eq!(FenSyntaxError::SideToMove.to_string(), "the side to move is 'w' or 'b'");
        let error: &dyn core::error::Error = &FenSyntaxError::FieldCount;
        assert!(error.source().is_none());
    }

    /// Each repair of the lenient reader: the text it accepts, what it reads, and the error the strict reader gives instead.
    #[test]
    fn the_lenient_reader_repairs_what_the_issue_lists_and_the_strict_one_refuses() {
        let starting = Setup::starting();
        let mut seven_halfmoves = starting;
        seven_halfmoves.set_halfmove_clock(7);
        let cases = [
            (
                "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR\tw\tKQkq\t-\t0\t1",
                starting,
                FenSyntaxError::Whitespace,
            ),
            (
                "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w   KQkq  - 0 1",
                starting,
                FenSyntaxError::Whitespace,
            ),
            (
                " \t rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1 \t ",
                starting,
                FenSyntaxError::Whitespace,
            ),
            (
                "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 7",
                seven_halfmoves,
                FenSyntaxError::FieldCount,
            ),
            (
                "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq -",
                starting,
                FenSyntaxError::FieldCount,
            ),
            (
                "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 0",
                starting,
                FenSyntaxError::FullmoveNumber,
            ),
        ];
        for (fen, expected, strict_error) in cases {
            assert_eq!(Setup::from_fen_lenient(fen), Ok(expected), "{fen:?}");
            assert_eq!(rejected(fen), Some(strict_error), "{fen:?}");
        }
    }

    #[test]
    fn the_perft_position_without_counters_reads_with_0_and_1() {
        let fen = PERFT_POSITIONS[1];
        let written = Setup::from_fen_lenient(fen).map(|setup| setup.fen().to_string());
        assert_eq!(written, Ok(format!("{fen} 0 1")));
    }

    #[test]
    fn the_lenient_reader_still_needs_four_to_six_fields_and_valid_ones() {
        let lenient = |fen: &str| Setup::from_fen_lenient(fen).err();
        assert_eq!(lenient(""), Some(FenSyntaxError::FieldCount));
        assert_eq!(lenient(" \t "), Some(FenSyntaxError::FieldCount));
        assert_eq!(
            lenient("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq"),
            Some(FenSyntaxError::FieldCount)
        );
        assert_eq!(lenient(&format!("{STARTING} 1")), Some(FenSyntaxError::FieldCount));
        assert_eq!(lenient(&with_field(2, "QK")), Some(FenSyntaxError::CastlingRights));
        assert_eq!(lenient(&with_field(4, "-1")), Some(FenSyntaxError::HalfmoveClock));
        assert_eq!(lenient(&with_field(5, "x")), Some(FenSyntaxError::FullmoveNumber));
        // A line break is not one of the blanks the lenient reader skips.
        assert_eq!(lenient(&format!("{STARTING}\n")), Some(FenSyntaxError::FullmoveNumber));
    }

    #[test]
    fn both_readers_agree_on_valid_fens_and_the_lenient_one_refuses_hostile_input() {
        for fen in valid_fens() {
            assert_eq!(Setup::from_fen_lenient(fen), Setup::from_fen(fen), "{fen}");
            for end in 0..fen.len() {
                let _ = Setup::from_fen_lenient(&fen[..end]);
            }
            for index in 0..fen.len() {
                let broken = format!("{}é{}", &fen[..index], &fen[index + 1..]);
                assert!(Setup::from_fen_lenient(&broken).is_err(), "{broken:?}");
            }
        }
        let mebibyte = 1 << 20;
        assert!(Setup::from_fen_lenient(&format!("{STARTING}{}", " \t".repeat(mebibyte))).is_ok());
        assert_eq!(
            Setup::from_fen_lenient(&format!("{} w - -", "8/".repeat(mebibyte / 2))).err(),
            Some(FenSyntaxError::RankCount)
        );
    }

    /// `fen` with one byte replaced, inserted or removed, the byte drawn from the characters FEN uses and a few it does not.
    fn mutated(fen: &str, generator: &mut Xorshift) -> String {
        const ALPHABET: &[u8] = b"pnbrqkPNBRQK0123456789/ wb-KQkqaeh36\t\x0Bx";
        let mut bytes = fen.as_bytes().to_vec();
        let at = generator.below(bytes.len() + 1);
        let byte = ALPHABET[generator.below(ALPHABET.len())];
        match generator.below(3) {
            0 if at < bytes.len() => bytes[at] = byte,
            1 if at < bytes.len() => {
                bytes.remove(at);
            }
            _ => bytes.insert(at, byte),
        }
        String::from_utf8(bytes).unwrap_or_default()
    }

    /// The text of `fen` with its two counters written without leading zeros, as the writer writes them.
    fn without_leading_zeros(fen: &str) -> String {
        let mut fields: Vec<String> = fen.split(' ').map(str::to_owned).collect();
        for counter in &mut fields[4..] {
            *counter = counter.parse::<u32>().map_or_default(|number| number.to_string());
        }
        fields.join(" ")
    }

    /// Text read strictly comes back as it was, its counters aside; text read leniently gives a setup the strict reader reads back equal.
    #[test]
    fn read_text_is_written_back_as_the_standard_has_it() {
        let mut generator = Xorshift::new(0xFE1D_5EED_0000_0007);
        let (mut strict_accepted, mut lenient_accepted) = (0, 0);
        for _ in 0..20_000 {
            let fens = valid_fens();
            let mut text = fens[generator.below(fens.len())].to_owned();
            for _ in 0..=generator.below(2) {
                text = mutated(&text, &mut generator);
            }
            if let Ok(setup) = Setup::from_fen(&text) {
                strict_accepted += 1;
                assert_eq!(setup.fen().to_string(), without_leading_zeros(&text), "{text:?}");
            }
            if let Ok(setup) = Setup::from_fen_lenient(&text) {
                lenient_accepted += 1;
                assert_eq!(Setup::from_fen(&setup.fen().to_string()), Ok(setup), "{text:?}");
            }
        }
        assert!(
            strict_accepted > 1_000 && lenient_accepted > strict_accepted,
            "{strict_accepted} {lenient_accepted}"
        );
    }

    #[test]
    fn counters_are_written_without_leading_zeros() {
        let written = Setup::from_fen("8/8/8/8/8/8/8/8 w - - 007 012").map(|setup| setup.fen().to_string());
        assert_eq!(written, Ok("8/8/8/8/8/8/8/8 w - - 7 12".to_owned()));
        let fullmove = Setup::from_fen_lenient("8/8/8/8/8/8/8/8 w - - 0 00").map(|setup| setup.fullmove_number().get());
        assert_eq!(fullmove, Ok(1));
    }

    #[test]
    fn whitespace_is_checked_before_any_field() {
        let fen = "rnbqkbnx/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1 ";
        assert_eq!(rejected(fen), Some(FenSyntaxError::Whitespace));
    }

    #[test]
    fn a_rank_is_checked_from_its_first_character() {
        assert_eq!(
            rejected("/8/8/8/8/8/8/8 w - - 0 1"),
            Some(FenSyntaxError::RankLength(Rank::Eighth))
        );
        assert_eq!(
            rejected("pppppppp9/8/8/8/8/8/8/8 w - - 0 1"),
            Some(FenSyntaxError::PieceCharacter)
        );
        assert_eq!(
            rejected("pppppppp0/8/8/8/8/8/8/8 w - - 0 1"),
            Some(FenSyntaxError::PieceCharacter)
        );
    }

    #[test]
    fn a_position_is_read_from_a_fen_and_written_back() {
        for fen in valid_fens() {
            assert_eq!(
                Position::from_fen(fen).map(|position| position.fen().to_string()),
                Ok(fen.to_owned())
            );
        }
        let kiwipete = Position::from_fen_lenient(PERFT_POSITIONS[1]).map(|position| position.fen().to_string());
        assert_eq!(kiwipete, Ok(format!("{} 0 1", PERFT_POSITIONS[1])));
    }

    #[test]
    fn a_fen_error_says_whether_the_text_or_the_position_is_wrong() {
        use core::error::Error;
        let syntax = Position::from_fen("8/8/8/8/8/8/8/8 w - - 0").unwrap_err();
        assert_eq!(syntax, FenError::Syntax(FenSyntaxError::FieldCount));
        assert_eq!(
            syntax.source().map(ToString::to_string),
            Some(FenSyntaxError::FieldCount.to_string())
        );
        assert_eq!(syntax.to_string(), "the text is not a FEN");
        let position = Position::from_fen("8/8/8/8/8/8/8/8 w - - 0 1").unwrap_err();
        assert_eq!(position, FenError::Position(PositionError::MissingKing(Color::White)));
        let missing_king = PositionError::MissingKing(Color::White).to_string();
        assert_eq!(position.source().map(ToString::to_string), Some(missing_king));
        assert_eq!(
            position.to_string(),
            "the FEN is not a position the rules can play from"
        );
        assert_eq!(
            FenError::from(FenSyntaxError::SideToMove),
            FenError::Syntax(FenSyntaxError::SideToMove)
        );
        assert_eq!(
            FenError::from(PositionError::TooManyCheckers),
            FenError::Position(PositionError::TooManyCheckers)
        );
    }

    #[test]
    fn a_position_keeps_the_largest_counters() {
        let fen = "4k3/8/8/8/8/8/8/4K3 w - - 4294967295 4294967295";
        assert_eq!(
            Position::from_fen(fen).map(|position| position.fen().to_string()),
            Ok(fen.to_owned())
        );
    }

    #[test]
    fn a_position_is_read_leniently_from_a_fen() {
        let fen = "r3k2r/8/8/8/8/8/8/4K3\tw KQkq e3";
        assert_eq!(
            Position::from_fen_lenient(fen).map(|position| position.fen().to_string()),
            Ok("r3k2r/8/8/8/8/8/8/4K3 w kq - 0 1".to_owned())
        );
        assert_eq!(
            Position::from_fen(fen),
            Err(FenError::Syntax(FenSyntaxError::Whitespace))
        );
        let castling = "r3k2r/8/8/8/8/8/8/4K3 w KQkq - 0 1";
        assert_eq!(
            Position::from_fen(castling),
            Err(FenError::Position(PositionError::CastlingRights))
        );
        assert_eq!(
            Position::from_fen_lenient("4k3/8/8/8/8/8/8/8 w - -"),
            Err(FenError::Position(PositionError::MissingKing(Color::White)))
        );
        assert_eq!(
            Position::from_fen_lenient("4k3/8/8"),
            Err(FenError::Syntax(FenSyntaxError::FieldCount))
        );
    }

    /// The en passant square is written only when the capture is legal: the pawn stands beside the pushed one (FIDE Laws, Article 3.7.4.1) and its king is not in check afterwards (Article 3.9). The text reads back to the same position, less a square no pawn can use.
    #[test]
    fn a_fen_with_a_legal_en_passant_keeps_the_square_only_when_a_capture_is_legal() {
        for (reason, fen, expected) in [
            (
                "White takes",
                "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1",
                "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1",
            ),
            (
                "Black takes, every castling right kept",
                "rnbqkbnr/ppp1pppp/8/8/3pP3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 3",
                "rnbqkbnr/ppp1pppp/8/8/3pP3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 3",
            ),
            (
                "no en passant square",
                "4k3/8/8/3pP3/8/8/8/4K3 w - - 7 31",
                "4k3/8/8/3pP3/8/8/8/4K3 w - - 7 31",
            ),
            (
                "no pawn beside the pushed pawn",
                "4k3/8/8/3p4/8/8/8/4K3 w - d6 0 1",
                "4k3/8/8/3p4/8/8/8/4K3 w - - 0 1",
            ),
            (
                "after 1. e4",
                "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1",
                "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1",
            ),
            (
                "the capturer pinned on a diagonal",
                "4k3/6b1/8/3pP3/8/2K5/8/8 w - d6 0 1",
                "4k3/6b1/8/3pP3/8/2K5/8/8 w - - 0 1",
            ),
            (
                "both pawns leave the rank of the king and a rook",
                "8/8/8/K2pP2r/8/8/8/4k3 w - d6 0 1",
                "8/8/8/K2pP2r/8/8/8/4k3 w - - 0 1",
            ),
            (
                "two capturers, one pinned",
                "4k3/6b1/8/2PpP3/8/2K5/8/8 w - d6 0 1",
                "4k3/6b1/8/2PpP3/8/2K5/8/8 w - d6 0 1",
            ),
            (
                "taking the pawn that gives check",
                "8/8/8/3pP3/4K3/8/8/k7 w - d6 0 1",
                "8/8/8/3pP3/4K3/8/8/k7 w - d6 0 1",
            ),
            (
                "a check by another piece",
                "8/8/8/3pP3/8/8/8/r3K2k w - d6 0 1",
                "8/8/8/3pP3/8/8/8/r3K2k w - - 0 1",
            ),
            (
                "a double check",
                "8/8/8/3pP3/4K3/8/8/k3r3 w - d6 0 1",
                "8/8/8/3pP3/4K3/8/8/k3r3 w - - 0 1",
            ),
            (
                "the capturer pinned on a file",
                "4r1k1/8/8/3pP3/8/8/8/4K3 w - d6 0 1",
                "4r1k1/8/8/3pP3/8/8/8/4K3 w - - 0 1",
            ),
            (
                "a check the pushed pawn uncovered",
                "2b1k3/8/8/3pP3/6K1/8/8/8 w - d6 0 1",
                "2b1k3/8/8/3pP3/6K1/8/8/8 w - - 0 1",
            ),
            (
                "a capture on an edge file",
                "4k3/8/8/pP6/8/8/8/4K3 w - a6 0 1",
                "4k3/8/8/pP6/8/8/8/4K3 w - a6 0 1",
            ),
            (
                "a pawn of Black pinned on a diagonal",
                "8/8/2k5/8/3Pp3/8/6B1/4K3 b - d3 0 1",
                "8/8/2k5/8/3Pp3/8/6B1/4K3 b - - 0 1",
            ),
        ] {
            let position = Position::from_fen(fen).unwrap();
            assert_eq!(position.fen_with_legal_en_passant().to_string(), expected, "{reason}");
            assert_eq!(position.fen().to_string(), fen, "{reason}: the standard form");
            let read = Position::from_fen(expected).unwrap();
            assert_eq!(read.board(), position.board(), "{reason}");
            assert_eq!(read.side_to_move(), position.side_to_move(), "{reason}");
            assert_eq!(read.castling_rights(), position.castling_rights(), "{reason}");
            assert_eq!(read.en_passant_square(), position.legal_en_passant_square(), "{reason}");
            assert_eq!(read.halfmove_clock(), position.halfmove_clock(), "{reason}");
            assert_eq!(read.fullmove_number(), position.fullmove_number(), "{reason}");
            assert_eq!(read.zobrist(), position.zobrist(), "{reason}");
            let moves: Vec<_> = position.legal_moves().iter().collect();
            assert_eq!(read.legal_moves().iter().collect::<Vec<_>>(), moves, "{reason}");
        }
    }
}
