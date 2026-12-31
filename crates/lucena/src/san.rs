//! SAN: a move in Standard Algebraic Notation, as the PGN standard writes it (section 8.2.3).
//!
//! Games are written in SAN: `e4`, `Nf3`, `exd5`, `O-O`, `e8=Q+`. A [`San`] is the text read, held without a position: what it names (a role, a destination, the disambiguation written, a capture, a promotion, or castling) and its check or mate suffix. It is read from text or bytes, to the letter of the standard or leniently, and written back in the standard's form.

use core::fmt::{self, Display, Formatter};
use core::str::FromStr;

use crate::{Bitboard, CastlingSide, Color, File, Move, Piece, Position, Rank, Role, Square};

/// The longest SAN, in bytes: "SAN moves can be as short as two characters (e.g., "d4"), or as long as seven characters (e.g., "Qa6xb7#", "fxg1=Q+")" (PGN standard, section 8.2.3.6).
const LONGEST: usize = 7;

mod conversion;
mod reading;

use conversion::CaptureMarker;
use reading::{Reading, read};

/// A move in SAN, as read: castling, or a piece's move with the disambiguation, capture and promotion written; and its suffix.
///
/// It is `Copy`, a few bytes, and holds no position: `Nbd7` names a knight of the b-file going to d7 without saying which knights there are. Its `Display` writes the standard's form of what was read (PGN standard, section 8.2.3): the piece letter, none for a pawn; the origin's file and rank as written; `x` for a capture; the destination; `=` and the promotion's letter; `O-O` and `O-O-O` for castling; then `+` or `#`.
///
/// ```
/// use lucena::{Role, San, Square, Suffix};
///
/// let san = San::parse("fxg1=Q+")?;
/// assert_eq!(san.role(), Some(Role::Pawn));
/// assert_eq!(san.origin_file(), Some(lucena::File::F));
/// assert!(san.is_capture());
/// assert_eq!(san.destination(), Some(Square::G1));
/// assert_eq!(san.promotion(), Some(Role::Queen));
/// assert_eq!(san.suffix(), Some(Suffix::Check));
/// assert_eq!(san.to_string(), "fxg1=Q+");
/// # Ok::<(), lucena::SanSyntaxError>(())
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct San {
    movement: Movement,
    suffix: Option<Suffix>,
}

/// What a SAN names, without its suffix.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Movement {
    Castling(CastlingSide),
    Piece {
        role: Role,
        origin_file: Option<File>,
        origin_rank: Option<Rank>,
        capture: bool,
        destination: Square,
        promotion: Option<Role>,
    },
}

/// The sign after a SAN: `+` for a check, `#` for a checkmate (PGN standard, section 8.2.3.5).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Suffix {
    /// `+`: the move gives check.
    Check,
    /// `#`: the move gives checkmate.
    Checkmate,
}

impl Suffix {
    /// The sign of the move that led to `position` (PGN standard, section 8.2.3.5): [`Suffix::Checkmate`] when the side to move is in check without a legal move, [`Suffix::Check`] when it is in check with one, and `None` when it is not in check, stalemate included. Any position has an answer.
    ///
    /// ```
    /// use lucena::{Position, Suffix};
    ///
    /// let fools_mate = Position::from_fen("rnb1kbnr/pppp1ppp/8/4p3/6Pq/5P2/PPPPP2P/RNBQKBNR w KQkq - 1 3")?;
    /// assert_eq!(Suffix::of(&fools_mate), Some(Suffix::Checkmate));
    /// assert_eq!(Suffix::of(&Position::starting()), None);
    /// # Ok::<(), lucena::FenError>(())
    /// ```
    #[must_use]
    pub fn of(position: &Position) -> Option<Suffix> {
        if !position.is_check() {
            None
        } else if position.has_legal_move() {
            Some(Suffix::Check)
        } else {
            Some(Suffix::Checkmate)
        }
    }
}

impl San {
    /// Reads a SAN to the letter of the PGN standard, section 8.2.3: `e4`, `exd5`, `Nbd7`, `R1a3`, `Qh4xe1`, `e8=Q`, `O-O`, `O-O-O`, each with at most one `+` or `#` after it.
    ///
    /// ```
    /// use lucena::{San, Square};
    ///
    /// let san = San::parse("Nbd7")?;
    /// assert_eq!(san.destination(), Some(Square::D7));
    /// assert!(San::parse("0-0").is_err(), "the standard writes castling with the letter O");
    /// # Ok::<(), lucena::SanSyntaxError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// A [`SanSyntaxError`] naming the first fault met, checked in this order: no byte, the length, the null move; then the first byte (castling, a piece letter, a pawn's file); the destination, an `x` out of place, the origin written before it; the promotion; the suffix. Text that is not ASCII is refused the same way, never by a panic.
    pub fn parse(text: &str) -> Result<San, SanSyntaxError> {
        San::parse_bytes(text.as_bytes())
    }

    /// Reads a SAN from bytes, as [`San::parse`] reads text, so that bytes read from a stream need no UTF-8 check first.
    ///
    /// ```
    /// use lucena::San;
    ///
    /// assert_eq!(San::parse_bytes(b"O-O+")?, San::parse("O-O+")?);
    /// assert!(San::parse_bytes(b"\xFFe4").is_err());
    /// # Ok::<(), lucena::SanSyntaxError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// A [`SanSyntaxError`], as for [`San::parse`].
    pub fn parse_bytes(bytes: &[u8]) -> Result<San, SanSyntaxError> {
        read(bytes, Reading::Strict)
    }

    /// Reads a SAN as [`San::parse`] does, and also the departures from the standard common in real games: castling with zeros (`0-0`, `0-0-0`); a promotion without `=` or with a lowercase letter (`e8Q`, `e8=q`, `e8q`), a `b` right after the destination being a bishop, never a file; and a pawn's capture without `x` (`ed5`). What it reads is written in the standard's form: `0-0` as `O-O`, `e8q` as `e8=Q`, `ed5` as `exd5`.
    ///
    /// Annotations such as `!` or `?`, and `e.p.`, are refused here as by [`San::parse`]: splitting them off is the work of a PGN reader.
    ///
    /// ```
    /// use lucena::San;
    ///
    /// assert_eq!(San::parse_lenient("0-0")?.to_string(), "O-O");
    /// assert_eq!(San::parse_lenient("bxc8b")?.to_string(), "bxc8=B");
    /// assert!(San::parse("bxc8b").is_err());
    /// # Ok::<(), lucena::SanSyntaxError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// A [`SanSyntaxError`] naming the first fault met, as for [`San::parse`].
    pub fn parse_lenient(text: &str) -> Result<San, SanSyntaxError> {
        San::parse_bytes_lenient(text.as_bytes())
    }

    /// Reads a SAN from bytes, as [`San::parse_lenient`] reads text.
    ///
    /// ```
    /// use lucena::San;
    ///
    /// assert_eq!(San::parse_bytes_lenient(b"e8q")?, San::parse("e8=Q")?);
    /// # Ok::<(), lucena::SanSyntaxError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// A [`SanSyntaxError`], as for [`San::parse_lenient`].
    #[inline]
    pub fn parse_bytes_lenient(bytes: &[u8]) -> Result<San, SanSyntaxError> {
        read(bytes, Reading::Lenient)
    }

    /// The SAN of a legal move of `position`, in the PGN standard's export form (section 8.2.3): the origin written only as far as needed to tell the piece from the others of its role that may legally go to the same square (section 8.2.3.4), a pawn's capture with its file, and `+` or `#` when the move checks or mates (section 8.2.3.5).
    ///
    /// The other pieces of the role are found from the destination's lines and jumps under the position's check and pin masks, without generating the legal moves; the suffix, from the position after the move. Nothing is allocated.
    ///
    /// ```
    /// use lucena::{Position, San, Square};
    ///
    /// let position = Position::from_fen("4k3/8/8/8/8/8/8/1N2KN2 w - - 0 1")?;
    /// let moves = position.legal_moves();
    /// let knight = moves.iter().find(|candidate| candidate.origin() == Square::B1 && candidate.destination() == Square::D2);
    /// let knight = knight.expect("the knight of b1 goes to d2");
    /// assert_eq!(San::from_move(&position, knight).to_string(), "Nbd2");
    /// # Ok::<(), lucena::FenError>(())
    /// ```
    ///
    /// # Preconditions
    ///
    /// `chess_move` is legal in `position`, as one of its [`Position::legal_moves`]; debug builds check it. Given another move, the SAN is written for it without regard to legality, and nothing panics.
    #[must_use]
    pub fn from_move(position: &Position, chess_move: Move) -> San {
        let san = San::from_move_without_suffix(position, chess_move);
        san.with_suffix(Suffix::of(&position.play_unchecked(chess_move)))
    }

    /// The SAN of a legal move of `position`, as [`San::from_move`] writes it but without its `+` or `#`: the move is not played to find whether it checks.
    ///
    /// [`San::suffix`] is `None` on it whatever the move does, so that `None` does not say that the move gives no check. When the move checks or mates, its text is not the PGN standard's export form, which writes the sign (section 8.2.3.5); [`Suffix::of`] gives the sign from the position after the move, and [`San::with_suffix`] adds it.
    ///
    /// ```
    /// use lucena::{Position, San, Suffix, Uci};
    ///
    /// let position = Position::from_fen("6k1/5ppp/8/8/8/8/8/R3K3 w - - 0 1")?;
    /// let mate = Uci::parse("a1a8")?.to_move(&position)?;
    /// let san = San::from_move_without_suffix(&position, mate);
    /// assert_eq!(san.to_string(), "Ra8");
    ///
    /// let after = position.play(mate)?;
    /// assert_eq!(san.with_suffix(Suffix::of(&after)).to_string(), "Ra8#");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Preconditions
    ///
    /// `chess_move` is legal in `position`, as one of its [`Position::legal_moves`]; debug builds check it. Given another move, the SAN is written for it without regard to legality, and nothing panics.
    #[must_use]
    pub fn from_move_without_suffix(position: &Position, chess_move: Move) -> San {
        debug_assert!(
            position.is_legal(chess_move),
            "{chess_move:?} is not legal in {}",
            position.fen()
        );
        let movement = if let Some(side) = chess_move.castling_side() {
            Movement::Castling(side)
        } else {
            let role = chess_move.role();
            let origin = chess_move.origin();
            let destination = chess_move.destination();
            let (origin_file, origin_rank) = match role {
                Role::Pawn => (chess_move.is_capture().then_some(origin.file()), None),
                Role::King => (None, None),
                _ => disambiguation(position.origins_to(role, destination).without(origin), origin),
            };
            Movement::Piece {
                role,
                origin_file,
                origin_rank,
                capture: chess_move.is_capture(),
                destination,
                promotion: chess_move.promotion(),
            }
        };
        San { movement, suffix: None }
    }

    /// The same SAN with `suffix` in place of its own; `None` removes it.
    ///
    /// ```
    /// use lucena::{San, Suffix};
    ///
    /// let check = San::parse("Qh7+")?;
    /// assert_eq!(check.with_suffix(Some(Suffix::Checkmate)).to_string(), "Qh7#");
    /// assert_eq!(check.with_suffix(None).to_string(), "Qh7");
    /// # Ok::<(), lucena::SanSyntaxError>(())
    /// ```
    #[must_use]
    pub const fn with_suffix(self, suffix: Option<Suffix>) -> San {
        San {
            movement: self.movement,
            suffix,
        }
    }

    /// The legal move of `position` this SAN names, its `x` agreeing with whether the move captures, en passant included; its suffix is not looked at (decision 0008).
    ///
    /// No list of the position's moves is built: a knight's, bishop's, rook's or queen's origins are found from the destination's lines and jumps under the position's check and pin masks, and only the move found is built; for a pawn, whose origin comes from the destination and the file written, for the king and for castling, only the moves of the one origin are generated. Nothing is allocated.
    ///
    /// ```
    /// use lucena::{Position, San, SanError, Square};
    ///
    /// let position = Position::from_fen("4k3/8/8/8/8/8/8/1N2KN2 w - - 0 1")?;
    /// let knight = San::parse("Nbd2")?.to_move(&position)?;
    /// assert_eq!((knight.origin(), knight.destination()), (Square::B1, Square::D2));
    /// assert_eq!(San::parse("Nd2")?.to_move(&position), Err(SanError::Ambiguous));
    /// assert_eq!(San::parse("Nbxd2")?.to_move(&position), Err(SanError::Illegal));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`SanError::Illegal`] when no legal move matches: no such piece, a destination it cannot reach, castling not allowed, a promotion missing or not allowed, an origin written that is not the piece's, or an `x` that disagrees with the move; [`SanError::Ambiguous`] when several legal moves match, the origin written not telling them apart.
    pub fn to_move(&self, position: &Position) -> Result<Move, SanError> {
        self.find_move(position, CaptureMarker::Checked)
    }

    /// The legal move of `position` this SAN names, as [`San::to_move`] finds it but without looking at its `x`: `Nxf3` names a knight's move to an empty f3, `Nf3` its capture there (decision 0008). With [`San::parse_lenient`], it replays SAN as real games write it.
    ///
    /// ```
    /// use lucena::{Position, San, SanError, Square};
    ///
    /// let start = Position::starting();
    /// let san = San::parse("Nxf3")?;
    /// assert_eq!(san.to_move(&start), Err(SanError::Illegal));
    /// let chess_move = san.to_move_lenient(&start)?;
    /// assert_eq!((chess_move.origin(), chess_move.is_capture()), (Square::G1, false));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// A [`SanError`], as for [`San::to_move`], a wrong `x` aside.
    pub fn to_move_lenient(&self, position: &Position) -> Result<Move, SanError> {
        self.find_move(position, CaptureMarker::Ignored)
    }

    /// The side castled towards, when the SAN is castling.
    #[must_use]
    pub const fn castling_side(self) -> Option<CastlingSide> {
        match self.movement {
            Movement::Castling(side) => Some(side),
            Movement::Piece { .. } => None,
        }
    }

    /// The role of the piece moved, `Pawn` when no letter is written; `None` for castling.
    #[must_use]
    pub const fn role(self) -> Option<Role> {
        match self.movement {
            Movement::Piece { role, .. } => Some(role),
            Movement::Castling(_) => None,
        }
    }

    /// The origin's file, when it is written: a pawn's capture, or a piece's disambiguation.
    #[must_use]
    pub const fn origin_file(self) -> Option<File> {
        match self.movement {
            Movement::Piece { origin_file, .. } => origin_file,
            Movement::Castling(_) => None,
        }
    }

    /// The origin's rank, when a piece's disambiguation writes it.
    #[must_use]
    pub const fn origin_rank(self) -> Option<Rank> {
        match self.movement {
            Movement::Piece { origin_rank, .. } => origin_rank,
            Movement::Castling(_) => None,
        }
    }

    /// Whether the SAN is written as a capture, with `x`.
    #[must_use]
    pub const fn is_capture(self) -> bool {
        match self.movement {
            Movement::Piece { capture, .. } => capture,
            Movement::Castling(_) => false,
        }
    }

    /// The square the piece goes to; `None` for castling.
    #[must_use]
    pub const fn destination(self) -> Option<Square> {
        match self.movement {
            Movement::Piece { destination, .. } => Some(destination),
            Movement::Castling(_) => None,
        }
    }

    /// The role a pawn promotes to, when one is written.
    #[must_use]
    pub const fn promotion(self) -> Option<Role> {
        match self.movement {
            Movement::Piece { promotion, .. } => promotion,
            Movement::Castling(_) => None,
        }
    }

    /// The check or mate sign written after the move, as read.
    #[must_use]
    pub const fn suffix(self) -> Option<Suffix> {
        self.suffix
    }
}

/// What a piece's SAN writes of its `origin` when `others` hold the other pieces of its role that may go to the same square: nothing when there is none, else the file if none of them shares it, else the rank if none shares it, else both (PGN standard, section 8.2.3.4).
fn disambiguation(others: Bitboard, origin: Square) -> (Option<File>, Option<Rank>) {
    if others.is_empty() {
        (None, None)
    } else if (others & Bitboard::from_file(origin.file())).is_empty() {
        (Some(origin.file()), None)
    } else if (others & Bitboard::from_rank(origin.rank())).is_empty() {
        (None, Some(origin.rank()))
    } else {
        (Some(origin.file()), Some(origin.rank()))
    }
}

/// A role's uppercase letter (PGN standard, section 8.2.3.2).
const fn role_letter(role: Role) -> char {
    Piece::new(Color::White, role).fen_letter()
}

impl Display for San {
    /// Writes the standard's form (PGN standard, section 8.2.3): `Nbd7`, `exd5`, `e8=Q+`, `O-O-O#`.
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        // Written at once: a call of the formatter for each character takes longer than naming the move. Nine bytes hold every part a `San` has room for, more than a SAN ever writes.
        let mut text = [0_u8; 9];
        let mut length = 0;
        let mut push = |character: char| {
            debug_assert!(
                length < text.len() && character.is_ascii(),
                "{character:?} has no place"
            );
            if let (Some(place), Ok(byte)) = (text.get_mut(length), u8::try_from(character)) {
                *place = byte;
                length += 1;
            }
        };
        match self.movement {
            Movement::Castling(CastlingSide::King) => "O-O".chars().for_each(&mut push),
            Movement::Castling(CastlingSide::Queen) => "O-O-O".chars().for_each(&mut push),
            Movement::Piece {
                role,
                origin_file,
                origin_rank,
                capture,
                destination,
                promotion,
            } => {
                if role != Role::Pawn {
                    push(role_letter(role));
                }
                if let Some(file) = origin_file {
                    push(file.letter());
                }
                if let Some(rank) = origin_rank {
                    push(rank.digit());
                }
                if capture {
                    push('x');
                }
                push(destination.file().letter());
                push(destination.rank().digit());
                if let Some(promotion) = promotion {
                    push('=');
                    push(role_letter(promotion));
                }
            }
        }
        match self.suffix {
            Some(Suffix::Check) => push('+'),
            Some(Suffix::Checkmate) => push('#'),
            None => {}
        }
        let written = text.get(..length).unwrap_or_default();
        formatter.write_str(core::str::from_utf8(written).map_err(|_| fmt::Error)?)
    }
}

impl FromStr for San {
    type Err = SanSyntaxError;

    /// Reads a SAN to the letter of the standard, as [`San::parse`] does.
    fn from_str(text: &str) -> Result<San, SanSyntaxError> {
        San::parse(text)
    }
}

/// Why a text is not a SAN: the first fault met, reading from left to right.
///
/// ```
/// use lucena::{San, SanSyntaxError};
///
/// assert_eq!(San::parse("Pe4"), Err(SanSyntaxError::Role));
/// assert_eq!(San::parse("e8=K"), Err(SanSyntaxError::Promotion));
/// assert_eq!(San::parse("e4!"), Err(SanSyntaxError::Suffix));
/// ```
#[non_exhaustive]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum SanSyntaxError {
    /// No byte at all.
    Empty,
    /// Longer than 7 bytes, the longest SAN (PGN standard, section 8.2.3.6).
    Length,
    /// `--`, the null move some programs write, which is no move of a piece.
    NullMove,
    /// An uppercase letter other than `K`, `Q`, `R`, `B`, `N` where a piece letter goes; the pawn has none (section 8.2.3.2).
    Role,
    /// The origin written before the destination is not a file, a rank or a square; for a pawn, anything but a file next to the destination's before `x`.
    Disambiguation,
    /// An `x` with no destination after it, or more than one; a pawn's capture without its origin file, or, read strictly, a pawn's origin file without `x`.
    CaptureMarker,
    /// No square where the destination goes.
    Destination,
    /// A promotion on a piece's move, with or without `=`, to a square off the first and last ranks, or to a role other than `Q`, `R`, `B`, `N`; read strictly, one written without `=` or in lowercase.
    Promotion,
    /// Text starting as castling, with `O`, or with `0` read leniently, that is neither `O-O` nor `O-O-O`.
    Castling,
    /// Something after the move other than one `+` or `#`: a second sign, an annotation such as `!` or `?`, `e.p.`, a space.
    Suffix,
}

impl Display for SanSyntaxError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            SanSyntaxError::Empty => "a SAN is not empty",
            SanSyntaxError::Length => "a SAN is at most seven characters long, such as Qa6xb7#",
            SanSyntaxError::NullMove => "-- is the null move, which no piece makes",
            SanSyntaxError::Role => "a SAN starts with one of K, Q, R, B and N for a piece, or with a file for a pawn",
            SanSyntaxError::Disambiguation => {
                "the origin written before a SAN's destination is not a file, a rank or a square"
            }
            SanSyntaxError::CaptureMarker => "a SAN's x is misplaced: one, before the destination, after a pawn's file",
            SanSyntaxError::Destination => "a SAN names no destination square",
            SanSyntaxError::Promotion => "a SAN's promotion is not a pawn's =Q, =R, =B or =N on the first or last rank",
            SanSyntaxError::Castling => "castling is written O-O or O-O-O",
            SanSyntaxError::Suffix => "a SAN ends with at most one + or #",
        })
    }
}

impl core::error::Error for SanSyntaxError {}

/// Why a SAN names no move of a position: no legal move matches, or several do.
///
/// ```
/// use lucena::{Position, San, SanError};
///
/// let start = Position::starting();
/// assert_eq!(San::parse("e5")?.to_move(&start), Err(SanError::Illegal));
/// assert_eq!(SanError::Illegal.to_string(), "no legal move of the position matches the SAN");
/// # Ok::<(), lucena::SanSyntaxError>(())
/// ```
#[non_exhaustive]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum SanError {
    /// No legal move of the position matches the SAN.
    Illegal,
    /// Several legal moves match: the origin written does not tell them apart (PGN standard, section 8.2.3.4).
    Ambiguous,
}

impl Display for SanError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            SanError::Illegal => "no legal move of the position matches the SAN",
            SanError::Ambiguous => {
                "several legal moves of the position match the SAN, its origin not telling them apart"
            }
        })
    }
}

impl core::error::Error for SanError {}

#[cfg(test)]
mod tests {
    use super::{San, SanError, SanSyntaxError, Suffix};
    use crate::{CastlingSide, File, Move, Position, Rank, Role, Square};

    type Parts = (
        Option<Role>,
        Option<File>,
        Option<Rank>,
        bool,
        Option<Square>,
        Option<Role>,
        Option<Suffix>,
    );

    fn parts(san: San) -> Parts {
        (
            san.role(),
            san.origin_file(),
            san.origin_rank(),
            san.is_capture(),
            san.destination(),
            san.promotion(),
            san.suffix(),
        )
    }

    /// The forms of the PGN standard, section 8.2.3: a pawn's advance and capture (8.2.3.3), a piece's move, disambiguated by file, by rank and by both (8.2.3.4), a promotion (8.2.3.3), the suffixes (8.2.3.5) and the seven-character examples of 8.2.3.6.
    #[test]
    fn the_standard_forms_are_read_and_written_back() {
        let pawn = Some(Role::Pawn);
        let examples: [(&str, Parts); 9] = [
            ("e4", (pawn, None, None, false, Some(Square::E4), None, None)),
            ("exd5", (pawn, Some(File::E), None, true, Some(Square::D5), None, None)),
            (
                "Nf3",
                (Some(Role::Knight), None, None, false, Some(Square::F3), None, None),
            ),
            (
                "Nbd7",
                (
                    Some(Role::Knight),
                    Some(File::B),
                    None,
                    false,
                    Some(Square::D7),
                    None,
                    None,
                ),
            ),
            (
                "R1a3",
                (
                    Some(Role::Rook),
                    None,
                    Some(Rank::First),
                    false,
                    Some(Square::A3),
                    None,
                    None,
                ),
            ),
            (
                "Qh4xe1",
                (
                    Some(Role::Queen),
                    Some(File::H),
                    Some(Rank::Fourth),
                    true,
                    Some(Square::E1),
                    None,
                    None,
                ),
            ),
            (
                "e8=Q",
                (pawn, None, None, false, Some(Square::E8), Some(Role::Queen), None),
            ),
            (
                "fxg1=Q+",
                (
                    pawn,
                    Some(File::F),
                    None,
                    true,
                    Some(Square::G1),
                    Some(Role::Queen),
                    Some(Suffix::Check),
                ),
            ),
            (
                "Qa6xb7#",
                (
                    Some(Role::Queen),
                    Some(File::A),
                    Some(Rank::Sixth),
                    true,
                    Some(Square::B7),
                    None,
                    Some(Suffix::Checkmate),
                ),
            ),
        ];
        for (text, expected) in examples {
            let san = San::parse(text).unwrap();
            assert_eq!(parts(san), expected, "{text}");
            assert_eq!(san.castling_side(), None, "{text}");
            assert_eq!(san.to_string(), text);
        }
        for promotion in ["e8=Q", "e8=R", "e8=B", "e8=N", "a1=N", "Kd2", "Bxc4"] {
            assert_eq!(San::parse(promotion).unwrap().to_string(), promotion);
        }
    }

    #[test]
    fn castling_is_written_with_capital_os() {
        for (text, side, suffix) in [
            ("O-O", CastlingSide::King, None),
            ("O-O-O", CastlingSide::Queen, None),
            ("O-O+", CastlingSide::King, Some(Suffix::Check)),
            ("O-O-O#", CastlingSide::Queen, Some(Suffix::Checkmate)),
        ] {
            let san = San::parse(text).unwrap();
            assert_eq!((san.castling_side(), san.suffix()), (Some(side), suffix), "{text}");
            assert_eq!(parts(san), (None, None, None, false, None, None, suffix), "{text}");
            assert_eq!(san.to_string(), text);
        }
    }

    #[test]
    fn each_fault_is_named() {
        let long = "e4".repeat(500_000);
        let faults = [
            ("", SanSyntaxError::Empty),
            ("Qa6xb7#+", SanSyntaxError::Length),
            (long.as_str(), SanSyntaxError::Length),
            ("--", SanSyntaxError::NullMove),
            ("Pe4", SanSyntaxError::Role),
            ("Xe4", SanSyntaxError::Role),
            ("Na1b2c3", SanSyntaxError::Disambiguation),
            ("N11f3", SanSyntaxError::Disambiguation),
            ("e4xd5", SanSyntaxError::Disambiguation),
            ("e2e4", SanSyntaxError::Disambiguation),
            ("Nx", SanSyntaxError::CaptureMarker),
            ("Nf3x", SanSyntaxError::CaptureMarker),
            ("Nfxxg3", SanSyntaxError::CaptureMarker),
            ("xd5", SanSyntaxError::CaptureMarker),
            ("ed5", SanSyntaxError::CaptureMarker),
            ("N", SanSyntaxError::Destination),
            ("Nf", SanSyntaxError::Destination),
            ("Ni3", SanSyntaxError::Destination),
            ("e", SanSyntaxError::Destination),
            ("9e4", SanSyntaxError::Destination),
            ("0-0", SanSyntaxError::Destination),
            ("Nf3=Q", SanSyntaxError::Promotion),
            ("e7=Q", SanSyntaxError::Promotion),
            ("e8=K", SanSyntaxError::Promotion),
            ("e8=", SanSyntaxError::Promotion),
            ("e8=q", SanSyntaxError::Promotion),
            ("e8Q", SanSyntaxError::Promotion),
            ("e8b", SanSyntaxError::Promotion),
            ("O", SanSyntaxError::Castling),
            ("O-", SanSyntaxError::Castling),
            ("OO", SanSyntaxError::Castling),
            ("O-O-", SanSyntaxError::Castling),
            ("O-O-O-O", SanSyntaxError::Castling),
            ("e4++", SanSyntaxError::Suffix),
            ("e4+#", SanSyntaxError::Suffix),
            ("e4!", SanSyntaxError::Suffix),
            ("e4?!", SanSyntaxError::Suffix),
            ("d6e.p.", SanSyntaxError::Suffix),
            ("e4 ", SanSyntaxError::Suffix),
            ("O-O!", SanSyntaxError::Suffix),
            ("Nif3", SanSyntaxError::Disambiguation),
            ("N9f3", SanSyntaxError::Disambiguation),
            ("N0f3", SanSyntaxError::Disambiguation),
            ("exe5", SanSyntaxError::Disambiguation),
            ("axc5", SanSyntaxError::Disambiguation),
            ("hxa4", SanSyntaxError::Disambiguation),
            ("Nxf3x4", SanSyntaxError::CaptureMarker),
            ("exd4x5", SanSyntaxError::CaptureMarker),
            ("Nf3x4", SanSyntaxError::CaptureMarker),
            ("Nfx3", SanSyntaxError::CaptureMarker),
            ("ex4", SanSyntaxError::CaptureMarker),
            ("Nf3b", SanSyntaxError::Promotion),
            ("Ke1Q", SanSyntaxError::Promotion),
            ("Bxc8b", SanSyntaxError::Promotion),
            ("e4+e5", SanSyntaxError::Suffix),
        ];
        for (text, fault) in faults {
            assert_eq!(San::parse(text), Err(fault), "{text:?}");
            assert_eq!(San::parse_bytes(text.as_bytes()), Err(fault), "{text:?}");
            assert_ne!(fault.to_string(), "");
        }
    }

    #[test]
    fn hostile_input_is_refused_without_panicking() {
        assert_eq!(San::parse("é4"), Err(SanSyntaxError::Destination));
        assert_eq!(San::parse("Né4"), Err(SanSyntaxError::Destination));
        assert_eq!(San::parse("e4é"), Err(SanSyntaxError::Suffix));
        assert_eq!(San::parse_bytes(&[0xff, 0xfe]), Err(SanSyntaxError::Destination));
        assert_eq!(San::parse_bytes(&[b'e', b'4', 0x80]), Err(SanSyntaxError::Suffix));
        assert_eq!(
            San::parse_bytes(&[b'N', 0xc3, 0xa9, b'4']),
            Err(SanSyntaxError::Destination)
        );
        for length in 0..=8 {
            for byte in 0..=u8::MAX {
                let bytes = vec![byte; length];
                let _ = San::parse_bytes(&bytes);
            }
        }
    }

    #[test]
    fn from_str_reads_as_parse_does() {
        for text in ["e4", "O-O", "Nbd7+", "", "Pe4", "e8=Q#"] {
            assert_eq!(text.parse::<San>(), San::parse(text), "{text}");
        }
    }

    /// Each departure of the lenient reader, and the standard's form it is written in.
    #[test]
    fn the_lenient_reader_reads_the_listed_departures() {
        for (text, written) in [
            ("0-0", "O-O"),
            ("0-0-0+", "O-O-O+"),
            ("0-0#", "O-O#"),
            ("e8Q", "e8=Q"),
            ("e8=q", "e8=Q"),
            ("e8q", "e8=Q"),
            ("e8n+", "e8=N+"),
            ("bxc8b", "bxc8=B"),
            ("bxc8B#", "bxc8=B#"),
            ("a1r", "a1=R"),
            ("ed5", "exd5"),
        ] {
            let san = San::parse_lenient(text).unwrap();
            assert_eq!(san.to_string(), written, "{text}");
            assert_eq!(San::parse_bytes_lenient(text.as_bytes()), Ok(san), "{text}");
            assert!(San::parse(text).is_err(), "{text} is not the standard's form");
            assert_eq!(San::parse(written), Ok(san), "{text}");
        }
    }

    #[test]
    fn the_lenient_reader_reads_the_standard_forms_too() {
        for text in [
            "e4", "exd5", "Nbd7", "R1a3", "Qh4xe1", "e8=Q", "fxg1=Q+", "O-O", "O-O-O#", "Qa6xb7#",
        ] {
            assert_eq!(San::parse_lenient(text), San::parse(text), "{text}");
        }
    }

    #[test]
    fn the_lenient_reader_refuses_what_is_not_listed() {
        for (text, fault) in [
            ("", SanSyntaxError::Empty),
            ("Qa6xb7#+", SanSyntaxError::Length),
            ("--", SanSyntaxError::NullMove),
            ("Pe4", SanSyntaxError::Role),
            ("e4xd5", SanSyntaxError::Disambiguation),
            ("xd5", SanSyntaxError::CaptureMarker),
            ("Nf", SanSyntaxError::Destination),
            ("e8=K", SanSyntaxError::Promotion),
            ("e8k", SanSyntaxError::Promotion),
            ("e8p", SanSyntaxError::Promotion),
            ("e7Q", SanSyntaxError::Promotion),
            ("Nf3=Q", SanSyntaxError::Promotion),
            ("Ke1Q", SanSyntaxError::Promotion),
            ("Bxc8b", SanSyntaxError::Promotion),
            ("ee5", SanSyntaxError::Disambiguation),
            ("ac5", SanSyntaxError::Disambiguation),
            ("0-0-", SanSyntaxError::Castling),
            ("0-O", SanSyntaxError::Castling),
            ("O-0", SanSyntaxError::Castling),
            ("e4!", SanSyntaxError::Suffix),
            ("d6e.p.", SanSyntaxError::Suffix),
            ("e4++", SanSyntaxError::Suffix),
        ] {
            assert_eq!(San::parse_lenient(text), Err(fault), "{text:?}");
        }
        for length in 0..=8 {
            for byte in 0..=u8::MAX {
                let _ = San::parse_bytes_lenient(&vec![byte; length]);
            }
        }
    }

    /// Every form of the PGN standard's grammar (section 8.2.3), built here from its parts: each piece to each square with each origin written and with or without `x`, each pawn's advance and capture from each file next to the destination, each promotion on the first and last ranks, each with each suffix.
    #[test]
    fn every_form_of_the_grammar_is_read_to_its_parts_and_written_back() {
        let suffixes = [("", None), ("+", Some(Suffix::Check)), ("#", Some(Suffix::Checkmate))];
        let pieces = [
            ('K', Role::King),
            ('Q', Role::Queen),
            ('R', Role::Rook),
            ('B', Role::Bishop),
            ('N', Role::Knight),
        ];
        let origins = [
            ("", None, None),
            ("a", Some(File::A), None),
            ("h", Some(File::H), None),
            ("1", None, Some(Rank::First)),
            ("8", None, Some(Rank::Eighth)),
            ("c5", Some(File::C), Some(Rank::Fifth)),
        ];
        let promotions = [
            ("", None),
            ("=Q", Some(Role::Queen)),
            ("=R", Some(Role::Rook)),
            ("=B", Some(Role::Bishop)),
            ("=N", Some(Role::Knight)),
        ];
        let mut checked = 0;
        let mut check = |text: String, expected: Parts| {
            for san in [San::parse(&text), San::parse_lenient(&text)] {
                let san = san.unwrap_or_else(|fault| panic!("{text}: {fault:?}"));
                assert_eq!(parts(san), expected, "{text}");
                assert_eq!(san.to_string(), text);
            }
            checked += 1;
        };
        for destination in Square::ALL {
            let name = destination.to_string();
            for (sign, suffix) in suffixes {
                for (letter, role) in pieces {
                    for (origin, file, rank) in origins {
                        for capture in [false, true] {
                            let marker = if capture { "x" } else { "" };
                            check(
                                format!("{letter}{origin}{marker}{name}{sign}"),
                                (Some(role), file, rank, capture, Some(destination), None, suffix),
                            );
                        }
                    }
                }
                let last_rank = matches!(destination.rank(), Rank::First | Rank::Eighth);
                for (written, promotion) in promotions {
                    if promotion.is_some() && !last_rank {
                        continue;
                    }
                    check(
                        format!("{name}{written}{sign}"),
                        (
                            Some(Role::Pawn),
                            None,
                            None,
                            false,
                            Some(destination),
                            promotion,
                            suffix,
                        ),
                    );
                    for step in [-1, 1] {
                        let Some(origin) = destination.offset(step, 0) else {
                            continue;
                        };
                        check(
                            format!("{}x{name}{written}{sign}", origin.file().letter()),
                            (
                                Some(Role::Pawn),
                                Some(origin.file()),
                                None,
                                true,
                                Some(destination),
                                promotion,
                                suffix,
                            ),
                        );
                    }
                }
            }
        }
        assert_eq!(
            checked,
            64 * 3 * (5 * 6 * 2 + 1 + 2) - 8 * 3 * 2 + 16 * 3 * 4 * 3 - 4 * 3 * 4
        );
    }

    /// The SAN of the legal move from `origin` to `destination` of `fen`.
    fn written(fen: &str, origin: Square, destination: Square, promotion: Option<Role>) -> String {
        let position = Position::from_fen(fen).unwrap();
        let chess_move = position
            .legal_moves()
            .iter()
            .find(|candidate| {
                (candidate.origin(), candidate.destination(), candidate.promotion()) == (origin, destination, promotion)
            })
            .unwrap_or_else(|| panic!("no move from {origin} to {destination} in {fen}"));
        San::from_move(&position, chess_move).to_string()
    }

    /// Positions built for each rule of the standard's SAN, section 8.2.3, the expected text derived from its rules: the disambiguation of 8.2.3.4 among the legal moves only, the pawn captures and promotions of 8.2.3.3, castling, and the suffixes of 8.2.3.5.
    #[test]
    fn a_move_is_written_as_the_standard_says() {
        let knights = "4k3/8/8/8/8/8/8/1N2KN2 w - - 0 1";
        let rooks = "4k3/8/8/R7/8/8/8/R3K3 w - - 0 1";
        let queens = "4k3/8/8/8/8/Q7/8/Q1Q1K3 w - - 0 1";
        let promoting = "4k3/P7/8/8/8/8/8/4K3 w - - 0 1";
        let castling = "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1";
        let cases = [
            (knights, Square::B1, Square::D2, None, "Nbd2"),
            (knights, Square::F1, Square::D2, None, "Nfd2"),
            (knights, Square::B1, Square::C3, None, "Nc3"),
            (rooks, Square::A1, Square::A3, None, "R1a3"),
            (rooks, Square::A5, Square::A3, None, "R5a3"),
            (rooks, Square::A1, Square::B1, None, "Rb1"),
            (queens, Square::A1, Square::B2, None, "Qa1b2"),
            (queens, Square::A3, Square::B2, None, "Q3b2"),
            (queens, Square::C1, Square::B2, None, "Qcb2"),
            (
                "4k3/4r3/8/8/8/1N6/4N3/4K3 w - - 0 1",
                Square::B3,
                Square::D4,
                None,
                "Nd4",
            ),
            (
                "4k3/8/8/3p4/4P3/8/8/4K3 w - - 0 1",
                Square::E4,
                Square::D5,
                None,
                "exd5",
            ),
            (
                "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 2",
                Square::E5,
                Square::D6,
                None,
                "exd6",
            ),
            (promoting, Square::A7, Square::A8, Some(Role::Queen), "a8=Q+"),
            (promoting, Square::A7, Square::A8, Some(Role::Rook), "a8=R+"),
            (promoting, Square::A7, Square::A8, Some(Role::Bishop), "a8=B"),
            (promoting, Square::A7, Square::A8, Some(Role::Knight), "a8=N"),
            (castling, Square::E1, Square::G1, None, "O-O"),
            (castling, Square::E1, Square::C1, None, "O-O-O"),
            ("5k2/8/8/8/8/8/8/4K2R w K - 0 1", Square::E1, Square::G1, None, "O-O+"),
            ("4k3/8/8/8/8/8/8/R3K3 w - - 0 1", Square::A1, Square::A8, None, "Ra8+"),
            (
                "6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1",
                Square::A1,
                Square::A8,
                None,
                "Ra8#",
            ),
            (
                "4rkr1/4p1p1/8/8/8/8/8/4K2R w K - 0 1",
                Square::E1,
                Square::G1,
                None,
                "O-O#",
            ),
            (
                "k7/2P5/1K6/8/8/8/8/8 w - - 0 1",
                Square::C7,
                Square::C8,
                Some(Role::Queen),
                "c8=Q#",
            ),
            (
                "6bk/7p/8/3pP3/8/8/8/B3K3 w - d6 0 2",
                Square::E5,
                Square::D6,
                None,
                "exd6#",
            ),
            ("r3k3/8/8/8/8/8/8/4K3 b q - 0 1", Square::E8, Square::C8, None, "O-O-O"),
            (
                "4k3/8/8/8/8/8/p7/4K3 b - - 0 1",
                Square::A2,
                Square::A1,
                Some(Role::Knight),
                "a1=N",
            ),
        ];
        for (fen, origin, destination, promotion, expected) in cases {
            assert_eq!(written(fen, origin, destination, promotion), expected, "{fen}");
        }
    }

    /// A conversion's origin, destination and promotion, or its error.
    type Converted = Result<(Square, Square, Option<Role>), SanError>;

    /// The squares and promotion of the move `text` names in `fen`, converted strictly then leniently.
    fn converted(fen: &str, text: &str) -> [Converted; 2] {
        let position = Position::from_fen(fen).unwrap();
        let san = San::parse_lenient(text).unwrap();
        let parts = |found: Move| (found.origin(), found.destination(), found.promotion());
        [
            san.to_move(&position).map(parts),
            san.to_move_lenient(&position).map(parts),
        ]
    }

    /// Positions built for each rule decision 0008 states, converted strictly and leniently.
    #[test]
    fn a_san_converts_to_the_one_legal_move_it_names() {
        use SanError::{Ambiguous, Illegal};
        let knights = "4k3/8/8/8/8/8/8/1N2KN2 w - - 0 1";
        let pinned = "4k3/4r3/8/8/8/1N6/4N3/4K3 w - - 0 1";
        let queens = "4k3/8/8/8/8/Q7/8/Q1Q1K3 w - - 0 1";
        let capture = "4k3/8/8/8/8/2p5/8/1N2K3 w - - 0 1";
        let castling = "4kr2/8/8/8/8/8/8/R3K2R w KQ - 0 1";
        let rook = "4k3/8/8/8/8/8/8/4K2R w K - 0 1";
        let promoting = "4k3/P7/8/8/8/8/8/4K3 w - - 0 1";
        let start = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
        let black = "r3k3/8/8/8/8/8/p7/4K3 b q - 0 1";
        let both = |result| [result, result];
        let cases = [
            (knights, "Nd2", both(Err(Ambiguous))),
            (knights, "Nbd2", both(Ok((Square::B1, Square::D2, None)))),
            (knights, "Nfd2", both(Ok((Square::F1, Square::D2, None)))),
            (knights, "N1d2", both(Err(Ambiguous))),
            (knights, "Nxd2", [Err(Illegal), Err(Ambiguous)]),
            (knights, "Nb1d2", both(Ok((Square::B1, Square::D2, None)))),
            (pinned, "Nd4", both(Ok((Square::B3, Square::D4, None)))),
            (pinned, "Nbd4", both(Ok((Square::B3, Square::D4, None)))),
            (pinned, "Ned4", both(Err(Illegal))),
            (queens, "Qa1b2", both(Ok((Square::A1, Square::B2, None)))),
            (queens, "Q3b2", both(Ok((Square::A3, Square::B2, None)))),
            (queens, "Qcb2", both(Ok((Square::C1, Square::B2, None)))),
            (queens, "Qb2", both(Err(Ambiguous))),
            (queens, "Qab2", both(Err(Ambiguous))),
            (queens, "Q1b2", both(Err(Ambiguous))),
            (capture, "Nxc3", both(Ok((Square::B1, Square::C3, None)))),
            (capture, "Nc3", [Err(Illegal), Ok((Square::B1, Square::C3, None))]),
            (capture, "Nxd2", [Err(Illegal), Ok((Square::B1, Square::D2, None))]),
            (capture, "Nxc3#", both(Ok((Square::B1, Square::C3, None)))),
            (castling, "O-O", both(Err(Illegal))),
            (castling, "O-O-O", both(Ok((Square::E1, Square::C1, None)))),
            (rook, "Kg1", both(Err(Illegal))),
            (rook, "Kf1", both(Ok((Square::E1, Square::F1, None)))),
            (rook, "Kd1e2", both(Err(Illegal))),
            (rook, "O-O+", both(Ok((Square::E1, Square::G1, None)))),
            (promoting, "a8", both(Err(Illegal))),
            (promoting, "a8=Q", both(Ok((Square::A7, Square::A8, Some(Role::Queen))))),
            (
                promoting,
                "a8=N+",
                both(Ok((Square::A7, Square::A8, Some(Role::Knight)))),
            ),
            // The piece on c5 goes to d6, and is no pawn.
            ("4k3/8/8/2BpP3/8/8/8/4K3 w - d6 0 2", "cxd6", both(Err(Illegal))),
            ("4k3/8/8/2KpP3/8/8/8/8 w - d6 0 2", "cxd6", both(Err(Illegal))),
            (
                "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 2",
                "exd6",
                both(Ok((Square::E5, Square::D6, None))),
            ),
            (
                "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 2",
                "ed6",
                [Ok((Square::E5, Square::D6, None)), Ok((Square::E5, Square::D6, None))],
            ),
            (
                "4k3/8/8/3p4/4P3/8/8/4K3 w - - 0 1",
                "exd5",
                both(Ok((Square::E4, Square::D5, None))),
            ),
            (
                "4k3/8/8/3p4/4P3/8/8/4K3 w - - 0 1",
                "e5",
                both(Ok((Square::E4, Square::E5, None))),
            ),
            (start, "e4", both(Ok((Square::E2, Square::E4, None)))),
            (start, "e3", both(Ok((Square::E2, Square::E3, None)))),
            (start, "e5", both(Err(Illegal))),
            (start, "Nf3", both(Ok((Square::G1, Square::F3, None)))),
            (start, "Nd2", both(Err(Illegal))),
            (start, "Bb5", both(Err(Illegal))),
            (start, "O-O", both(Err(Illegal))),
            (start, "dxe3", both(Err(Illegal))),
            ("4k3/8/8/8/8/4p3/4P3/4K3 w - - 0 1", "e4", both(Err(Illegal))),
            (black, "a1=N", both(Ok((Square::A2, Square::A1, Some(Role::Knight))))),
            (black, "O-O-O", both(Ok((Square::E8, Square::C8, None)))),
            (black, "Kd7", both(Ok((Square::E8, Square::D7, None)))),
            (black, "e5", both(Err(Illegal))),
            (
                "4k3/4p3/8/8/8/8/8/4K3 b - - 0 1",
                "e5",
                both(Ok((Square::E7, Square::E5, None))),
            ),
            (
                "4k3/8/8/8/8/8/8/R3K3 w - - 0 1",
                "Rxa8",
                [Err(Illegal), Ok((Square::A1, Square::A8, None))],
            ),
            ("4k3/8/8/8/8/8/1P6/4K3 w - - 0 1", "Ra3", both(Err(Illegal))),
        ];
        for (fen, text, expected) in cases {
            assert_eq!(converted(fen, text), expected, "{text} in {fen}");
        }
    }

    /// The sign is the one of the position after the move (PGN standard, section 8.2.3.5), whatever gives the check: the piece moved, a rook that castles, a promoted piece, a line an en passant capture opens, two pieces at once. Stalemate has none.
    #[test]
    fn the_sign_is_asked_of_the_position_after_the_move() {
        for (fen, origin, destination, promotion, bare, sign) in [
            (
                "4k3/8/8/8/8/8/8/R3K3 w - - 0 1",
                Square::A1,
                Square::A8,
                None,
                "Ra8",
                Some(Suffix::Check),
            ),
            (
                "6k1/5ppp/8/8/8/8/8/R3K3 w - - 0 1",
                Square::A1,
                Square::A8,
                None,
                "Ra8",
                Some(Suffix::Checkmate),
            ),
            (
                "7k/8/6K1/8/8/8/8/5Q2 w - - 0 1",
                Square::F1,
                Square::F7,
                None,
                "Qf7",
                None,
            ),
            (
                "5k2/8/8/8/8/8/8/4K2R w K - 0 1",
                Square::E1,
                Square::G1,
                None,
                "O-O",
                Some(Suffix::Check),
            ),
            (
                "6k1/P4ppp/8/8/8/8/8/4K3 w - - 0 1",
                Square::A7,
                Square::A8,
                Some(Role::Queen),
                "a8=Q",
                Some(Suffix::Checkmate),
            ),
            (
                "4k3/8/8/3pP3/8/8/8/K3R3 w - d6 0 1",
                Square::E5,
                Square::D6,
                None,
                "exd6",
                Some(Suffix::Check),
            ),
            (
                "4k3/8/8/8/8/8/8/R3K3 w - - 0 1",
                Square::A1,
                Square::A7,
                None,
                "Ra7",
                None,
            ),
            (
                "4k3/8/8/8/4N3/8/8/4RK2 w - - 0 1",
                Square::E4,
                Square::F6,
                None,
                "Nf6",
                Some(Suffix::Check),
            ),
            (
                "3qkr2/3p1p2/8/8/4N3/8/8/4RK2 w - - 0 1",
                Square::E4,
                Square::F6,
                None,
                "Nf6",
                Some(Suffix::Checkmate),
            ),
        ] {
            let position = Position::from_fen(fen).expect(fen);
            let chess_move = position
                .legal_moves()
                .iter()
                .find(|found| {
                    (found.origin(), found.destination(), found.promotion()) == (origin, destination, promotion)
                })
                .expect(fen);
            let without = San::from_move_without_suffix(&position, chess_move);
            assert_eq!((without.to_string().as_str(), without.suffix()), (bare, None), "{fen}");
            let after = position.play_unchecked(chess_move);
            assert_eq!(Suffix::of(&after), sign, "{fen}");
            assert_eq!(
                without.with_suffix(sign),
                San::from_move(&position, chess_move),
                "{fen}"
            );
        }
        let stalemate = Position::from_fen("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1").expect("a stalemate");
        assert!(stalemate.is_stalemate());
        assert_eq!(Suffix::of(&stalemate), None);
    }

    /// A SAN's sign is replaced or taken away, and nothing else changes.
    #[test]
    fn the_sign_of_a_san_is_replaced_and_removed() {
        for text in ["Nbd7", "exd5", "fxg1=Q", "O-O-O"] {
            let san = |sign: &str| San::parse(&format!("{text}{sign}")).expect(text);
            for sign in ["", "+", "#"] {
                assert_eq!(san(sign).with_suffix(None), san(""), "{text}{sign}");
                assert_eq!(san(sign).with_suffix(Some(Suffix::Check)), san("+"), "{text}{sign}");
                assert_eq!(san(sign).with_suffix(Some(Suffix::Checkmate)), san("#"), "{text}{sign}");
            }
        }
    }
}
