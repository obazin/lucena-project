//! The words stored games write for a move beside SAN: a pawn move with its letter or its origin, and the null move.
//!
//! lucena reads SAN close to the standard, and the [`Reader`](crate::Reader) reports any other word as a fault. Games written by hand or by older programs also hold `e2e4`, `Pe4`, `e4xd5`, `exe4`, `Z0` and `--`: [`read_word`] reads such a word, and [`read_refused_word`] the one a fault of the reader points to, so that a visitor can play it.

use core::fmt;

use lucena::{File, Move, Position, Rank, San, SanError, SanSyntaxError};

use crate::movetext;
use crate::tokens::Cursor;

/// A word of a movetext that stands for a move.
#[derive(Clone, Copy, Debug)]
pub enum Word {
    /// A move of a piece.
    Move(WrittenMove),
    /// A null move (`--`, `Z0`), which is never legal.
    NullMove,
}

/// A move as written: its SAN, and what a pawn move says beyond SAN. A [`San`] converts into one that says nothing more.
#[derive(Clone, Copy, Debug)]
pub struct WrittenMove {
    san: San,
    /// The rank a pawn move names as its origin (`e2e4`).
    pawn_origin: Option<Rank>,
    /// A pawn's advance written as a capture (`exe4`).
    superfluous_capture: bool,
}

impl From<San> for WrittenMove {
    fn from(san: San) -> WrittenMove {
        WrittenMove {
            san,
            pawn_origin: None,
            superfluous_capture: false,
        }
    }
}

impl fmt::Display for WrittenMove {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.san.fmt(formatter)
    }
}

impl WrittenMove {
    /// The legal move of `position` it names, its capture sign checked.
    ///
    /// # Errors
    ///
    /// [`SanError::Illegal`] when no legal move matches, [`SanError::Ambiguous`]
    /// when several do.
    pub fn to_move(self, position: &Position) -> Result<Move, SanError> {
        if self.superfluous_capture {
            return Err(SanError::Illegal);
        }
        self.checked_origin(self.san.to_move(position)?)
    }

    /// The legal move of `position` it names, its capture sign ignored.
    ///
    /// # Errors
    ///
    /// [`SanError::Illegal`] when no legal move matches, [`SanError::Ambiguous`]
    /// when several do.
    pub fn to_move_ignoring_capture(self, position: &Position) -> Result<Move, SanError> {
        self.checked_origin(self.san.to_move_lenient(position)?)
    }

    /// `chess_move`, unless the move as written names another origin.
    fn checked_origin(self, chess_move: Move) -> Result<Move, SanError> {
        match self.pawn_origin {
            Some(rank) if rank != chess_move.origin().rank() => Err(SanError::Illegal),
            _ => Ok(chess_move),
        }
    }
}

/// Reads a word of a movetext, without its move number or annotation marks: SAN as lucena reads it leniently, a null move, or a pawn move written with its letter or its origin (`Pe4`, `e2e4`, `e4xd5`, and `exe4` for an advance). `None` when it stands for no move.
///
/// ```
/// use edwards::{Word, read_word};
/// use lucena::{Position, Square};
///
/// let Some(Word::Move(written)) = read_word(b"e2e4") else { panic!("a move") };
/// let played = written.to_move(&Position::starting())?;
/// assert_eq!((played.origin(), played.destination()), (Square::E2, Square::E4));
/// assert!(matches!(read_word(b"Z0"), Some(Word::NullMove)));
/// assert!(read_word(b"hello").is_none());
/// # Ok::<(), lucena::SanError>(())
/// ```
#[must_use]
pub fn read_word(word: &[u8]) -> Option<Word> {
    match San::parse_bytes_lenient(word) {
        Ok(san) => Some(Word::Move(san.into())),
        Err(SanSyntaxError::NullMove) => Some(Word::NullMove),
        Err(_) if word == b"Z0" => Some(Word::NullMove),
        Err(_) => read_pawn_move(word).map(Word::Move),
    }
}

/// Reads the word the [`Reader`](crate::Reader) refused as SAN at `offset` of `input`, the offset of its [`PgnError`](crate::PgnError): the word ends where the reader ends it, and the `!`, `?`, `.` and `,` that end it are left out, as is an `e.p.`. `None` when it stands for no move.
///
/// ```
/// use edwards::{Word, read_refused_word};
///
/// let movetext = b"1. e2e4! e5";
/// assert!(matches!(read_refused_word(movetext, 3), Some(Word::Move(_))));
/// assert!(read_refused_word(movetext, 0).is_none());
/// ```
#[must_use]
pub fn read_refused_word(input: &[u8], offset: usize) -> Option<Word> {
    input.get(offset)?;
    let (_, mut word) = movetext::parts(Cursor::new(input, offset).word()).san?;
    while let [before @ .., b'!' | b'?' | b'.' | b','] = word {
        word = before;
    }
    read_word(word)
}

/// Reads a pawn move written with its letter or its origin: `Pe4`, `e2e4`,
/// `e4xd5`, and `exe4` for an advance. An origin written twice (`eexd5`) is
/// refused, and so is a file alone before an advance (`ee5`).
fn read_pawn_move(word: &[u8]) -> Option<WrittenMove> {
    let word = word.strip_prefix(b"P").unwrap_or(word);
    let (&file, rest) = word.split_first()?;
    let origin_file = File::from_letter(char::from(file))?;
    if let Ok(san) = San::parse_bytes_lenient(word) {
        return Some(san.into());
    }
    let (pawn_origin, rest) = match rest.split_first() {
        Some((&digit, after)) if digit.is_ascii_digit() => (Some(Rank::from_digit(char::from(digit))?), after),
        _ => (None, rest),
    };
    let (capture, destination) = match rest.strip_prefix(b"x") {
        Some(destination) => (true, destination),
        None => (false, rest),
    };
    let advance = File::from_letter(char::from(*destination.first()?))? == origin_file;
    let san = if advance {
        San::parse_bytes_lenient(destination)
    } else {
        San::parse_bytes_lenient(&[&[file, b'x'], destination].concat())
    }
    .ok()?;
    if advance && (san.origin_file().is_some() || (pawn_origin.is_none() && !capture)) {
        return None;
    }
    Some(WrittenMove {
        san,
        pawn_origin,
        superfluous_capture: advance && capture,
    })
}

#[cfg(test)]
mod tests {
    use super::{Word, read_refused_word, read_word};
    use crate::{Control, PgnError, PgnErrorKind, Reader, Visitor};
    use lucena::{Position, SanError, Square};

    /// The origin and destination of the move `word` names in `fen`, its capture sign checked.
    fn played(fen: &str, word: &str) -> Result<(Square, Square), SanError> {
        let position = Position::from_fen(fen).unwrap();
        let Some(Word::Move(written)) = read_word(word.as_bytes()) else {
            panic!("{word} is read as a move");
        };
        written
            .to_move(&position)
            .map(|chess_move| (chess_move.origin(), chess_move.destination()))
    }

    const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    /// After 1. e4 d5.
    const CAPTURE: &str = "rnbqkbnr/ppp1pppp/8/3p4/4P3/8/PPPP1PPP/RNBQKBNR w KQkq d6 0 2";

    #[test]
    fn san_is_read_as_lucena_reads_it() {
        assert_eq!(played(START, "e4"), Ok((Square::E2, Square::E4)));
        assert_eq!(played(START, "Nf3"), Ok((Square::G1, Square::F3)));
        assert_eq!(played(CAPTURE, "exd5"), Ok((Square::E4, Square::D5)));
    }

    #[test]
    fn a_pawn_move_is_read_with_its_letter_or_its_origin() {
        assert_eq!(played(START, "Pe4"), Ok((Square::E2, Square::E4)));
        assert_eq!(played(START, "e2e4"), Ok((Square::E2, Square::E4)));
        assert_eq!(played(START, "Pe2e4"), Ok((Square::E2, Square::E4)));
        assert_eq!(played(CAPTURE, "e4xd5"), Ok((Square::E4, Square::D5)));
        assert_eq!(played(CAPTURE, "e4d5"), Ok((Square::E4, Square::D5)));
        assert_eq!(played(CAPTURE, "Pexd5"), Ok((Square::E4, Square::D5)));
    }

    #[test]
    fn an_origin_the_move_does_not_start_from_is_illegal() {
        assert_eq!(played(START, "e3e4"), Err(SanError::Illegal));
        assert_eq!(played(CAPTURE, "e2xd5"), Err(SanError::Illegal));
    }

    #[test]
    fn an_advance_written_as_a_capture_is_legal_only_with_the_sign_ignored() {
        assert_eq!(played(START, "exe4"), Err(SanError::Illegal));
        let Some(Word::Move(written)) = read_word(b"exe4") else {
            panic!("exe4 is read as a move");
        };
        let advance = written.to_move_ignoring_capture(&Position::starting()).unwrap();
        assert_eq!((advance.origin(), advance.destination()), (Square::E2, Square::E4));
    }

    #[test]
    fn a_null_move_is_read_in_both_spellings() {
        assert!(matches!(read_word(b"--"), Some(Word::NullMove)));
        assert!(matches!(read_word(b"Z0"), Some(Word::NullMove)));
    }

    #[test]
    fn a_word_that_names_no_move_is_none() {
        for word in ["", "hello", "P", "e", "Pz4", "e2e", "1.", "+-", "\u{e9}4"] {
            assert!(read_word(word.as_bytes()).is_none(), "{word}");
        }
        // A pawn's origin written twice, or its file alone before an advance, is a slip of the pen, not a spelling.
        for word in ["eexd5", "exexd5", "e4exd5", "e4ed5", "Peexd5", "ee5", "Pdd4"] {
            assert!(read_word(word.as_bytes()).is_none(), "{word}");
        }
        assert!(read_word(&[0xff, 0xfe]).is_none());
        assert!(read_word(&[b'e'; 4096]).is_none());
    }

    #[test]
    fn a_refused_word_ends_where_the_token_does_and_loses_its_marks() {
        let movetext = b"1. e2e4!? {good} e7e5, (2. Pd4) Z0;rest";
        for (offset, expected_move) in [(3, true), (17, true), (27, true), (32, false)] {
            let word = read_refused_word(movetext, offset);
            assert_eq!(matches!(word, Some(Word::Move(_))), expected_move, "offset {offset}");
            assert!(word.is_some(), "offset {offset}");
        }
        assert!(matches!(read_refused_word(movetext, 32), Some(Word::NullMove)));
    }

    /// Whatever the reader ends a word at ends the refused one, and its `e.p.` is dropped as the reader drops it.
    #[test]
    fn a_refused_word_ends_where_the_reader_ends_it() {
        for ending in [
            &b"[%clk 1]"[..],
            b"]",
            b"<",
            b">",
            b"*",
            b"\x0B",
            b"\x0C",
            b"\xEF\xBB\xBF[A \"b\"]",
            b"e.p.",
            b"e.p. e5",
            b"!!,",
            b"?!.",
            b".,!",
        ] {
            let movetext = [&b"1. e4xd5"[..], ending].concat();
            let mut refused = Refused::default();
            let _ = Reader::new(&movetext).read_game(&mut refused);
            assert_eq!(refused.0.first(), Some(&3), "{}", movetext.escape_ascii());
            assert!(
                matches!(read_refused_word(&movetext, 3), Some(Word::Move(_))),
                "{}",
                movetext.escape_ascii()
            );
        }
    }

    /// The offsets of the words the reader refuses as SAN.
    #[derive(Default)]
    struct Refused(Vec<usize>);

    impl Visitor<'_> for Refused {
        type Output = ();

        fn error(&mut self, error: PgnError) -> Control {
            if matches!(error.kind(), PgnErrorKind::InvalidSan(_)) {
                self.0.push(error.offset());
            }
            Control::Continue
        }

        fn end_game(&mut self) {}
    }

    #[test]
    fn a_refused_word_past_the_input_is_none() {
        assert!(read_refused_word(b"e2e4", 4).is_none());
        assert!(read_refused_word(b"e2e4", 400).is_none());
        assert!(read_refused_word(b"", 0).is_none());
    }
}
