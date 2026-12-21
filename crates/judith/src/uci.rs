//! UCI moves: a move as the Universal Chess Interface writes it, its origin and destination squares then, for a promotion, the new role's letter.
//!
//! Engines and the programs that drive them exchange moves in this form: `e2e4`, `e7e8q`, and `e1g1` for White castling on the king's side, the king's move of two squares. A [`Uci`] is read from text or bytes, written back, built from a [`Move`], and converted to the legal move of a position it names.

use core::fmt::{self, Display, Formatter};
use core::str::FromStr;

use crate::{File, Move, Rank, Role, Square};

/// A move in UCI notation: an origin, a destination and, for a promotion, the role promoted to.
///
/// It is `Copy` and holds no position: `e2e4` names a move without saying that a pawn makes it. [`Uci::parse`] reads it as the UCI protocol writes it, squares in lowercase and the promotion letter one of `q`, `r`, `b`, `n`; its `Display` writes it back the same way. Castling is the king's move of two squares (`e1g1`, `e8c8`). The null move `0000` is refused: a [`Move`] is always a move of a piece.
///
/// ```
/// use judith::{Role, Square, Uci};
///
/// let promotion = Uci::parse("e7e8q")?;
/// assert_eq!((promotion.origin(), promotion.destination()), (Square::E7, Square::E8));
/// assert_eq!(promotion.promotion(), Some(Role::Queen));
/// assert_eq!(promotion.to_string(), "e7e8q");
/// # Ok::<(), judith::UciSyntaxError>(())
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Uci {
    origin: Square,
    destination: Square,
    promotion: Option<Role>,
}

impl Uci {
    /// Reads a UCI move from text: four or five ASCII characters, the origin and destination squares, then one of `q`, `r`, `b`, `n` for a promotion.
    ///
    /// # Errors
    ///
    /// A [`UciSyntaxError`] naming the first fault, checked in the order of its variants: the length, the null move `0000`, the origin, the destination, the promotion letter. Text that is not ASCII is refused the same way, never by a panic.
    pub fn parse(text: &str) -> Result<Uci, UciSyntaxError> {
        Uci::parse_bytes(text.as_bytes())
    }

    /// Reads a UCI move from bytes, as [`Uci::parse`] reads text, so that bytes read from a stream need no UTF-8 check first.
    ///
    /// # Errors
    ///
    /// A [`UciSyntaxError`], as for [`Uci::parse`]; bytes that are not ASCII are refused the same way.
    pub const fn parse_bytes(bytes: &[u8]) -> Result<Uci, UciSyntaxError> {
        let (squares, promotion) = match bytes {
            b"0000" => return Err(UciSyntaxError::NullMove),
            [origin_file, origin_rank, destination_file, destination_rank] => {
                ([*origin_file, *origin_rank, *destination_file, *destination_rank], None)
            }
            [origin_file, origin_rank, destination_file, destination_rank, letter] => (
                [*origin_file, *origin_rank, *destination_file, *destination_rank],
                Some(*letter),
            ),
            _ => return Err(UciSyntaxError::Length),
        };
        let Some(origin) = square_of(squares[0], squares[1]) else {
            return Err(UciSyntaxError::Origin);
        };
        let Some(destination) = square_of(squares[2], squares[3]) else {
            return Err(UciSyntaxError::Destination);
        };
        let promotion = match promotion {
            None => None,
            Some(b'q') => Some(Role::Queen),
            Some(b'r') => Some(Role::Rook),
            Some(b'b') => Some(Role::Bishop),
            Some(b'n') => Some(Role::Knight),
            Some(_) => return Err(UciSyntaxError::Promotion),
        };
        Ok(Uci {
            origin,
            destination,
            promotion,
        })
    }

    /// The UCI notation of a move: its origin, its destination and its promotion; castling as the king's move of two squares.
    ///
    /// ```
    /// use judith::{Position, Square, Uci};
    ///
    /// let start = Position::starting();
    /// let advance = start.legal_moves().iter().find(|candidate| candidate.destination() == Square::E4);
    /// let advance = advance.expect("the king's pawn advances two squares");
    /// assert_eq!(Uci::from_move(advance).to_string(), "e2e4");
    /// ```
    #[must_use]
    pub const fn from_move(chess_move: Move) -> Uci {
        Uci {
            origin: chess_move.origin(),
            destination: chess_move.destination(),
            promotion: chess_move.promotion(),
        }
    }

    /// The square the piece leaves; for castling, the king's.
    #[must_use]
    pub const fn origin(self) -> Square {
        self.origin
    }

    /// The square the piece reaches; for castling, the king's, two files from its origin.
    #[must_use]
    pub const fn destination(self) -> Square {
        self.destination
    }

    /// The role a pawn promotes to, when the move names one.
    #[must_use]
    pub const fn promotion(self) -> Option<Role> {
        self.promotion
    }
}

/// The square a file letter and a rank digit name, as bytes, or `None` when either is wrong.
const fn square_of(file: u8, rank: u8) -> Option<Square> {
    match (File::from_letter(file as char), Rank::from_digit(rank as char)) {
        (Some(file), Some(rank)) => Some(Square::new(file, rank)),
        _ => None,
    }
}

impl Display for Uci {
    /// Writes the move as the UCI protocol does: `e2e4`, `e7e8q`.
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}{}", self.origin, self.destination)?;
        match self.promotion {
            Some(Role::Queen) => formatter.write_str("q"),
            Some(Role::Rook) => formatter.write_str("r"),
            Some(Role::Bishop) => formatter.write_str("b"),
            Some(Role::Knight) => formatter.write_str("n"),
            // A move promotes only to a queen, a rook, a bishop or a knight.
            Some(Role::Pawn | Role::King) | None => Ok(()),
        }
    }
}

impl FromStr for Uci {
    type Err = UciSyntaxError;

    /// Reads a UCI move, as [`Uci::parse`] does.
    fn from_str(text: &str) -> Result<Uci, UciSyntaxError> {
        Uci::parse(text)
    }
}

/// Why a text is not a UCI move: the first fault found, checked in the order of the variants.
///
/// ```
/// use judith::{Uci, UciSyntaxError};
///
/// assert_eq!(Uci::parse("e2e"), Err(UciSyntaxError::Length));
/// assert_eq!(Uci::parse("0000"), Err(UciSyntaxError::NullMove));
/// assert_eq!(Uci::parse("e7e8Q"), Err(UciSyntaxError::Promotion));
/// ```
#[non_exhaustive]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum UciSyntaxError {
    /// Not four or five bytes long.
    Length,
    /// `0000`, the null move of the UCI protocol, which is no move of a piece.
    NullMove,
    /// The first two bytes are not a square's name, a file from `a` to `h` then a rank from `1` to `8`.
    Origin,
    /// The third and fourth bytes are not a square's name.
    Destination,
    /// The fifth byte is not `q`, `r`, `b` or `n`.
    Promotion,
}

impl Display for UciSyntaxError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            UciSyntaxError::Length => "a UCI move is four or five ASCII characters long, such as e2e4 or e7e8q",
            UciSyntaxError::NullMove => "0000 is the null move, which no piece makes",
            UciSyntaxError::Origin => "the first two characters of a UCI move are not a square, such as e2",
            UciSyntaxError::Destination => "the third and fourth characters of a UCI move are not a square, such as e4",
            UciSyntaxError::Promotion => "the fifth character of a UCI move is not a promotion letter, q, r, b or n",
        })
    }
}

impl core::error::Error for UciSyntaxError {}

#[cfg(test)]
mod tests {
    use super::{Uci, UciSyntaxError};
    use crate::{Position, Role, Square};

    /// The examples of the UCI protocol description (Stefan-Meyer Kahlen, April 2004, "Move format"): "e2e4, e7e5, e1g1 (white short castling), e7e8q (for promotion)".
    #[test]
    fn the_protocol_examples_are_read_and_written_back() {
        let examples = [
            ("e2e4", Square::E2, Square::E4, None),
            ("e7e5", Square::E7, Square::E5, None),
            ("e1g1", Square::E1, Square::G1, None),
            ("e7e8q", Square::E7, Square::E8, Some(Role::Queen)),
        ];
        for (text, origin, destination, promotion) in examples {
            let uci = Uci::parse(text).unwrap();
            assert_eq!(
                (uci.origin(), uci.destination(), uci.promotion()),
                (origin, destination, promotion),
                "{text}"
            );
            assert_eq!(uci.to_string(), text);
        }
    }

    #[test]
    fn each_promotion_letter_names_its_role() {
        for (letter, role) in [
            ('q', Role::Queen),
            ('r', Role::Rook),
            ('b', Role::Bishop),
            ('n', Role::Knight),
        ] {
            let text = format!("a7a8{letter}");
            assert_eq!(Uci::parse(&text).unwrap().promotion(), Some(role), "{text}");
            assert_eq!(Uci::parse(&text).unwrap().to_string(), text);
        }
    }

    #[test]
    fn each_fault_is_named() {
        let faults = [
            ("", UciSyntaxError::Length),
            ("e2e", UciSyntaxError::Length),
            ("e2e4qq", UciSyntaxError::Length),
            ("e7e8é", UciSyntaxError::Length),
            ("e2e4 ", UciSyntaxError::Promotion),
            ("0000", UciSyntaxError::NullMove),
            ("i2e4", UciSyntaxError::Origin),
            ("E2e4", UciSyntaxError::Origin),
            ("e9e4", UciSyntaxError::Origin),
            ("e2e9", UciSyntaxError::Destination),
            ("e2i4", UciSyntaxError::Destination),
            ("e7e8Q", UciSyntaxError::Promotion),
            ("e7e8k", UciSyntaxError::Promotion),
            ("e7e8p", UciSyntaxError::Promotion),
        ];
        for (text, fault) in faults {
            assert_eq!(Uci::parse(text), Err(fault), "{text:?}");
            assert_eq!(Uci::parse_bytes(text.as_bytes()), Err(fault), "{text:?}");
            assert_ne!(fault.to_string(), "");
        }
    }

    #[test]
    fn hostile_input_is_refused_without_panicking() {
        assert_eq!(Uci::parse("é2e4"), Err(UciSyntaxError::Origin));
        assert_eq!(Uci::parse_bytes(&[0xff, 0xfe, 0x80, 0x81]), Err(UciSyntaxError::Origin));
        assert_eq!(
            Uci::parse_bytes(&[b'e', b'2', b'e', b'4', 0xff]),
            Err(UciSyntaxError::Promotion)
        );
        assert_eq!(Uci::parse(&"e2e4".repeat(250_000)), Err(UciSyntaxError::Length));
    }

    #[test]
    fn from_str_reads_as_parse_does() {
        for text in ["e2e4", "e7e8n", "0000", "e2e"] {
            assert_eq!(text.parse::<Uci>(), Uci::parse(text), "{text}");
        }
    }

    #[test]
    fn a_move_is_written_by_its_squares_and_promotion() {
        let start = Position::starting();
        let knight = start
            .legal_moves()
            .iter()
            .find(|candidate| candidate.destination() == Square::F3)
            .unwrap();
        assert_eq!(Uci::from_move(knight).to_string(), "g1f3");
        let promoting = Position::from_fen("4k3/P7/8/8/8/8/8/4K3 w - - 0 1").unwrap();
        let mut written: Vec<String> = promoting
            .legal_moves()
            .iter()
            .filter(|candidate| candidate.is_promotion())
            .map(|candidate| Uci::from_move(candidate).to_string())
            .collect();
        written.sort();
        assert_eq!(written, ["a7a8b", "a7a8n", "a7a8q", "a7a8r"]);
        let castling = Position::from_fen("4k3/8/8/8/8/8/8/4K2R w K - 0 1").unwrap();
        let castling = castling
            .legal_moves()
            .iter()
            .find(|candidate| candidate.is_castling())
            .unwrap();
        assert_eq!(Uci::from_move(castling).to_string(), "e1g1");
    }
}
