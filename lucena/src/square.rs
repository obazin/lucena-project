//! Files, ranks and squares: where on the board.
//!
//! The squares are numbered from 0 (a1) to 63 (h8), rank by rank from White's side, as 8 × rank + file (Chess Programming Wiki, "Square Mapping Considerations", little-endian rank-file mapping).

/// A file: a column of the board, from a (White's queenside) to h.
///
/// ```
/// use lucena::File;
///
/// assert_eq!(File::from_letter('e'), Some(File::E));
/// assert_eq!(File::E.index(), 4);
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
#[repr(u8)]
pub enum File {
    /// The a-file.
    A,
    /// The b-file.
    B,
    /// The c-file.
    C,
    /// The d-file.
    D,
    /// The e-file.
    E,
    /// The f-file.
    F,
    /// The g-file.
    G,
    /// The h-file.
    H,
}

/// A rank: a row of the board, from the first (White's back rank) to the eighth.
///
/// ```
/// use lucena::Rank;
///
/// assert_eq!(Rank::from_digit('4'), Some(Rank::Fourth));
/// assert_eq!(Rank::Fourth.index(), 3);
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
#[repr(u8)]
pub enum Rank {
    /// The first rank, White's back rank.
    First,
    /// The second rank, where White's pawns start.
    Second,
    /// The third rank.
    Third,
    /// The fourth rank.
    Fourth,
    /// The fifth rank.
    Fifth,
    /// The sixth rank.
    Sixth,
    /// The seventh rank, where Black's pawns start.
    Seventh,
    /// The eighth rank, Black's back rank.
    Eighth,
}

impl File {
    /// The eight files, from a to h.
    pub const ALL: [File; 8] = [File::A, File::B, File::C, File::D, File::E, File::F, File::G, File::H];

    /// The file's index, from 0 (the a-file) to 7 (the h-file).
    #[must_use]
    pub const fn index(self) -> u8 {
        self as u8
    }

    /// The file of an index from 0 (a) to 7 (h), or `None` beyond.
    #[must_use]
    pub const fn from_index(index: u8) -> Option<File> {
        if index < 8 {
            Some(File::ALL[index as usize])
        } else {
            None
        }
    }

    /// The file a lowercase letter from 'a' to 'h' names, or `None` for any other character.
    #[must_use]
    pub const fn from_letter(letter: char) -> Option<File> {
        if letter.is_ascii_lowercase() && letter <= 'h' {
            File::from_index(letter as u8 - b'a')
        } else {
            None
        }
    }

    /// The file's lowercase letter, from 'a' to 'h'.
    #[must_use]
    pub const fn letter(self) -> char {
        (b'a' + self.index()) as char
    }
}

impl Rank {
    /// The eight ranks, from the first to the eighth.
    pub const ALL: [Rank; 8] = [
        Rank::First,
        Rank::Second,
        Rank::Third,
        Rank::Fourth,
        Rank::Fifth,
        Rank::Sixth,
        Rank::Seventh,
        Rank::Eighth,
    ];

    /// The rank's index, from 0 (the first rank) to 7 (the eighth).
    #[must_use]
    pub const fn index(self) -> u8 {
        self as u8
    }

    /// The rank of an index from 0 (first) to 7 (eighth), or `None` beyond.
    #[must_use]
    pub const fn from_index(index: u8) -> Option<Rank> {
        if index < 8 {
            Some(Rank::ALL[index as usize])
        } else {
            None
        }
    }

    /// The rank a digit from '1' to '8' names, or `None` for any other character.
    #[must_use]
    pub const fn from_digit(digit: char) -> Option<Rank> {
        if digit >= '1' && digit <= '8' {
            Rank::from_index(digit as u8 - b'1')
        } else {
            None
        }
    }

    /// The rank's digit, from '1' to '8'.
    #[must_use]
    pub const fn digit(self) -> char {
        (b'1' + self.index()) as char
    }
}

/// A square of the board, from a1 to h8.
///
/// It is the index 8 × rank + file, from 0 (a1) to 63 (h8), so every `Square` is on the board. It is read from and written as its name, a file letter then a rank digit.
///
/// ```
/// use lucena::{File, Rank, Square};
///
/// let square: Square = "e4".parse()?;
/// assert_eq!(square, Square::E4);
/// assert_eq!((square.file(), square.rank()), (File::E, Rank::Fourth));
/// assert_eq!(square.offset(1, 2), Some(Square::F6));
/// assert_eq!(square.to_string(), "e4");
/// # Ok::<(), lucena::SquareSyntaxError>(())
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Square(u8);

/// Defines each named square constant with its index and its name.
macro_rules! named_squares {
    ($($constant:ident = $index:literal, $name:literal;)*) => {
        impl Square {
            $(
                #[doc = concat!("The square ", $name, ".")]
                pub const $constant: Square = Square($index);
            )*
        }
    };
}

named_squares! {
    A1 = 0, "a1";
    B1 = 1, "b1";
    C1 = 2, "c1";
    D1 = 3, "d1";
    E1 = 4, "e1";
    F1 = 5, "f1";
    G1 = 6, "g1";
    H1 = 7, "h1";
    A2 = 8, "a2";
    B2 = 9, "b2";
    C2 = 10, "c2";
    D2 = 11, "d2";
    E2 = 12, "e2";
    F2 = 13, "f2";
    G2 = 14, "g2";
    H2 = 15, "h2";
    A3 = 16, "a3";
    B3 = 17, "b3";
    C3 = 18, "c3";
    D3 = 19, "d3";
    E3 = 20, "e3";
    F3 = 21, "f3";
    G3 = 22, "g3";
    H3 = 23, "h3";
    A4 = 24, "a4";
    B4 = 25, "b4";
    C4 = 26, "c4";
    D4 = 27, "d4";
    E4 = 28, "e4";
    F4 = 29, "f4";
    G4 = 30, "g4";
    H4 = 31, "h4";
    A5 = 32, "a5";
    B5 = 33, "b5";
    C5 = 34, "c5";
    D5 = 35, "d5";
    E5 = 36, "e5";
    F5 = 37, "f5";
    G5 = 38, "g5";
    H5 = 39, "h5";
    A6 = 40, "a6";
    B6 = 41, "b6";
    C6 = 42, "c6";
    D6 = 43, "d6";
    E6 = 44, "e6";
    F6 = 45, "f6";
    G6 = 46, "g6";
    H6 = 47, "h6";
    A7 = 48, "a7";
    B7 = 49, "b7";
    C7 = 50, "c7";
    D7 = 51, "d7";
    E7 = 52, "e7";
    F7 = 53, "f7";
    G7 = 54, "g7";
    H7 = 55, "h7";
    A8 = 56, "a8";
    B8 = 57, "b8";
    C8 = 58, "c8";
    D8 = 59, "d8";
    E8 = 60, "e8";
    F8 = 61, "f8";
    G8 = 62, "g8";
    H8 = 63, "h8";
}

impl Square {
    /// The 64 squares, from a1 to h8: a1 to h1, then a2 to h2, and so on.
    pub const ALL: [Square; 64] = {
        let mut all = [Square(0); 64];
        let mut index: u8 = 0;
        while index < 64 {
            all[index as usize] = Square(index);
            index += 1;
        }
        all
    };

    /// The square where `file` and `rank` cross.
    #[must_use]
    pub const fn new(file: File, rank: Rank) -> Square {
        Square(rank.index() * 8 + file.index())
    }

    /// The square of an index from 0 (a1) to 63 (h8), or `None` beyond.
    #[must_use]
    pub const fn from_index(index: u8) -> Option<Square> {
        if index < 64 { Some(Square(index)) } else { None }
    }

    /// The square of `index` modulo 64: the square itself for an index below 64.
    #[must_use]
    pub(crate) const fn from_index_modulo(index: u8) -> Square {
        Square(index % 64)
    }

    /// The square's index, 8 × rank + file, from 0 (a1) to 63 (h8).
    #[must_use]
    pub const fn index(self) -> u8 {
        self.0
    }

    /// The square's place in the piece placement of a FEN, which goes from the eighth rank to the first and along each rank from the a-file to the h-file (PGN standard §16.1.3.1): from 0 (a8) to 63 (h1).
    ///
    /// ```
    /// use lucena::Square;
    ///
    /// assert_eq!(Square::A8.fen_index(), 0);
    /// assert_eq!(Square::E5.fen_index(), 28);
    /// assert_eq!(Square::H1.fen_index(), 63);
    /// ```
    #[must_use]
    pub const fn fen_index(self) -> u8 {
        (7 - self.0 / 8) * 8 + self.0 % 8
    }

    /// The square's file.
    #[must_use]
    pub const fn file(self) -> File {
        File::ALL[(self.0 % 8) as usize]
    }

    /// The square's rank.
    #[must_use]
    pub const fn rank(self) -> Rank {
        Rank::ALL[(self.0 / 8) as usize]
    }

    /// The square `file_delta` files to the right (towards h) and `rank_delta` ranks up (towards the eighth), or `None` when that is off the board.
    #[must_use]
    pub const fn offset(self, file_delta: i8, rank_delta: i8) -> Option<Square> {
        let (Some(file), Some(rank)) = (
            self.file().index().checked_add_signed(file_delta),
            self.rank().index().checked_add_signed(rank_delta),
        ) else {
            return None;
        };
        if file < 8 && rank < 8 {
            Some(Square(rank * 8 + file))
        } else {
            None
        }
    }
}

impl core::fmt::Display for Square {
    /// Writes the square's name: its file letter, then its rank digit, as "e4".
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(formatter, "{}{}", self.file().letter(), self.rank().digit())
    }
}

impl core::fmt::Debug for Square {
    /// Writes the square's name, as [`Display`](core::fmt::Display) does.
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Display::fmt(self, formatter)
    }
}

impl core::str::FromStr for Square {
    type Err = SquareSyntaxError;

    /// Reads a square's name: a lowercase file letter from 'a' to 'h', then a rank digit from '1' to '8', and nothing else.
    fn from_str(name: &str) -> Result<Square, SquareSyntaxError> {
        let mut characters = name.chars();
        let (Some(file), Some(rank), None) = (characters.next(), characters.next(), characters.next()) else {
            return Err(SquareSyntaxError::Length);
        };
        let file = File::from_letter(file).ok_or(SquareSyntaxError::File)?;
        let rank = Rank::from_digit(rank).ok_or(SquareSyntaxError::Rank)?;
        Ok(Square::new(file, rank))
    }
}

/// Why a square's name was rejected: a name is a file letter from a to h followed by a rank digit from 1 to 8, such as "e4".
///
/// It is what [`Square`]'s [`FromStr`](core::str::FromStr) returns. When a name has several problems, the first is reported, in the order length, file, rank: "i9" is a [`File`](SquareSyntaxError::File) error.
///
/// ```
/// use lucena::{SquareSyntaxError, Square};
///
/// assert_eq!("e44".parse::<Square>(), Err(SquareSyntaxError::Length));
/// assert_eq!("E4".parse::<Square>(), Err(SquareSyntaxError::File));
/// assert_eq!("e9".parse::<Square>(), Err(SquareSyntaxError::Rank));
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[non_exhaustive]
pub enum SquareSyntaxError {
    /// The name is not two characters long.
    Length,
    /// The first character is not a file letter from a to h.
    File,
    /// The second character is not a rank digit from 1 to 8.
    Rank,
}

impl core::fmt::Display for SquareSyntaxError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let problem = match self {
            SquareSyntaxError::Length => "the name is not two characters long",
            SquareSyntaxError::File => "the first character is not a file letter",
            SquareSyntaxError::Rank => "the second character is not a rank digit",
        };
        write!(
            formatter,
            "{problem}: a square is named by a file from a to h then a rank from 1 to 8, such as e4"
        )
    }
}

impl core::error::Error for SquareSyntaxError {}

#[cfg(test)]
mod tests {
    use super::{File, Rank, Square, SquareSyntaxError};

    /// The squares as a FEN's piece placement goes through them (PGN standard §16.1.3.1): the eighth rank first, each rank from the a-file to the h-file.
    const FEN_ORDER: [&str; 64] = [
        "a8", "b8", "c8", "d8", "e8", "f8", "g8", "h8", "a7", "b7", "c7", "d7", "e7", "f7", "g7", "h7", "a6", "b6",
        "c6", "d6", "e6", "f6", "g6", "h6", "a5", "b5", "c5", "d5", "e5", "f5", "g5", "h5", "a4", "b4", "c4", "d4",
        "e4", "f4", "g4", "h4", "a3", "b3", "c3", "d3", "e3", "f3", "g3", "h3", "a2", "b2", "c2", "d2", "e2", "f2",
        "g2", "h2", "a1", "b1", "c1", "d1", "e1", "f1", "g1", "h1",
    ];

    #[test]
    fn the_fen_index_of_a_square_is_its_place_in_a_piece_placement() {
        for (index, name) in (0u8..).zip(FEN_ORDER) {
            let square: Square = name.parse().unwrap();
            assert_eq!(square.fen_index(), index, "{name}");
        }
    }

    const FILES: [(File, u8, char); 8] = [
        (File::A, 0, 'a'),
        (File::B, 1, 'b'),
        (File::C, 2, 'c'),
        (File::D, 3, 'd'),
        (File::E, 4, 'e'),
        (File::F, 5, 'f'),
        (File::G, 6, 'g'),
        (File::H, 7, 'h'),
    ];

    const RANKS: [(Rank, u8, char); 8] = [
        (Rank::First, 0, '1'),
        (Rank::Second, 1, '2'),
        (Rank::Third, 2, '3'),
        (Rank::Fourth, 3, '4'),
        (Rank::Fifth, 4, '5'),
        (Rank::Sixth, 5, '6'),
        (Rank::Seventh, 6, '7'),
        (Rank::Eighth, 7, '8'),
    ];

    #[test]
    fn each_file_has_its_index_and_letter() {
        for (file, index, letter) in FILES {
            assert_eq!(file.index(), index);
            assert_eq!(File::from_index(index), Some(file));
            assert_eq!(file.letter(), letter);
            assert_eq!(File::from_letter(letter), Some(file));
        }
        assert_eq!(File::ALL, FILES.map(|(file, _, _)| file));
    }

    #[test]
    fn each_rank_has_its_index_and_digit() {
        for (rank, index, digit) in RANKS {
            assert_eq!(rank.index(), index);
            assert_eq!(Rank::from_index(index), Some(rank));
            assert_eq!(rank.digit(), digit);
            assert_eq!(Rank::from_digit(digit), Some(rank));
        }
        assert_eq!(Rank::ALL, RANKS.map(|(rank, _, _)| rank));
    }

    #[test]
    fn an_index_beyond_the_board_is_no_file_or_rank() {
        for index in 8..=u8::MAX {
            assert_eq!(File::from_index(index), None);
            assert_eq!(Rank::from_index(index), None);
        }
    }

    #[test]
    fn any_other_character_is_no_file_or_rank() {
        for byte in 0..=127_u8 {
            let character = char::from(byte);
            if !('a'..='h').contains(&character) {
                assert_eq!(File::from_letter(character), None, "{character:?}");
            }
            if !('1'..='8').contains(&character) {
                assert_eq!(Rank::from_digit(character), None, "{character:?}");
            }
        }
        for character in ['é', '٣', '♔'] {
            assert_eq!(File::from_letter(character), None);
            assert_eq!(Rank::from_digit(character), None);
        }
    }

    #[test]
    fn a_square_index_is_eight_times_the_rank_plus_the_file() {
        for rank_index in 0..8_u8 {
            for file_index in 0..8_u8 {
                let (Some(file), Some(rank)) = (File::from_index(file_index), Rank::from_index(rank_index)) else {
                    panic!("file {file_index} or rank {rank_index} is missing");
                };
                let square = Square::new(file, rank);
                let index = 8 * rank_index + file_index;
                assert_eq!(square.index(), index);
                assert_eq!(Square::from_index(index), Some(square));
                assert_eq!(square.file(), file);
                assert_eq!(square.rank(), rank);
                assert_eq!(Square::ALL[usize::from(index)], square);
            }
        }
    }

    #[test]
    fn an_index_beyond_the_board_is_no_square() {
        for index in 64..=u8::MAX {
            assert_eq!(Square::from_index(index), None);
        }
    }

    #[test]
    fn the_named_constants_are_their_squares() {
        assert_eq!(Square::A1.index(), 0);
        assert_eq!(Square::H1.index(), 7);
        assert_eq!(Square::E4.index(), 28);
        assert_eq!(Square::A8.index(), 56);
        assert_eq!(Square::H8.index(), 63);
        assert_eq!(Square::new(File::D, Rank::Fifth), Square::D5);
    }

    #[test]
    fn an_offset_off_the_board_is_no_square() {
        assert_eq!(Square::A1.offset(-1, 0), None);
        assert_eq!(Square::A1.offset(0, -1), None);
        assert_eq!(Square::H8.offset(1, 0), None);
        assert_eq!(Square::H8.offset(0, 1), None);
        assert_eq!(Square::H1.offset(1, 0), None);
        assert_eq!(Square::A8.offset(-1, 0), None);
        assert_eq!(Square::E4.offset(i8::MAX, 0), None);
        assert_eq!(Square::E4.offset(0, i8::MIN), None);
        assert_eq!(Square::E4.offset(i8::MIN, i8::MAX), None);
    }

    #[test]
    fn an_offset_on_the_board_is_the_square_reached() {
        assert_eq!(Square::A1.offset(1, 1), Some(Square::B2));
        assert_eq!(Square::E4.offset(0, 0), Some(Square::E4));
        assert_eq!(Square::E4.offset(-4, 4), Some(Square::A8));
        assert_eq!(Square::E4.offset(3, -3), Some(Square::H1));
    }

    #[test]
    fn a_knight_in_a_corner_reaches_two_squares() {
        const KNIGHT: [(i8, i8); 8] = [(1, 2), (2, 1), (2, -1), (1, -2), (-1, -2), (-2, -1), (-2, 1), (-1, 2)];
        let reached = |square: Square| -> Vec<Square> {
            let mut squares: Vec<Square> = KNIGHT
                .iter()
                .filter_map(|&(file_delta, rank_delta)| square.offset(file_delta, rank_delta))
                .collect();
            squares.sort();
            squares
        };
        assert_eq!(reached(Square::A1), [Square::C2, Square::B3]);
        assert_eq!(reached(Square::H1), [Square::F2, Square::G3]);
        assert_eq!(reached(Square::A8), [Square::B6, Square::C7]);
        assert_eq!(reached(Square::H8), [Square::G6, Square::F7]);
    }

    #[test]
    fn every_square_reads_and_writes_its_name() {
        for rank in "12345678".chars() {
            for file in "abcdefgh".chars() {
                let name = format!("{file}{rank}");
                let square: Square = name.parse().unwrap_or_else(|_| panic!("{name} does not parse"));
                assert_eq!(square.file().letter(), file);
                assert_eq!(square.rank().digit(), rank);
                assert_eq!(square.to_string(), name);
                assert_eq!(format!("{square:?}"), name);
            }
        }
    }

    #[test]
    fn a_name_of_the_wrong_length_is_an_error() {
        for name in ["", "e", "e44", " e4", "e4 ", "é", "♔", "\u{80}", "é44"] {
            assert_eq!(name.parse::<Square>(), Err(SquareSyntaxError::Length), "{name:?}");
        }
        assert_eq!("e4".repeat(1 << 20).parse::<Square>(), Err(SquareSyntaxError::Length));
        assert_eq!("♔".repeat(1 << 20).parse::<Square>(), Err(SquareSyntaxError::Length));
    }

    #[test]
    fn the_first_problem_of_a_name_is_reported() {
        assert_eq!("i9".parse::<Square>(), Err(SquareSyntaxError::File));
        assert_eq!("E44".parse::<Square>(), Err(SquareSyntaxError::Length));
    }

    #[test]
    fn a_name_without_a_file_letter_first_is_an_error() {
        for name in ["E4", "i1", "4e", "11", "é4", "♔4", "\u{80}4", "\u{0}4"] {
            assert_eq!(name.parse::<Square>(), Err(SquareSyntaxError::File), "{name:?}");
        }
    }

    #[test]
    fn a_name_without_a_rank_digit_second_is_an_error() {
        for name in ["a0", "a9", "aa", "h\u{0}", "e ", "e\u{80}", "e٤"] {
            assert_eq!(name.parse::<Square>(), Err(SquareSyntaxError::Rank), "{name:?}");
        }
    }

    #[test]
    fn each_error_explains_what_a_square_name_is() {
        for error in [
            SquareSyntaxError::Length,
            SquareSyntaxError::File,
            SquareSyntaxError::Rank,
        ] {
            let message = error.to_string();
            assert!(message.contains("a to h") && message.contains("1 to 8"), "{message}");
        }
        assert!(SquareSyntaxError::Length.to_string().contains("two characters"));
        assert!(SquareSyntaxError::File.to_string().contains("first"));
        assert!(SquareSyntaxError::Rank.to_string().contains("second"));
    }

    /// Every named constant, written out with its name, in the order of the index: a1 to h1, then a2 to h2, and so on.
    const NAMED: [(Square, &str); 64] = [
        (Square::A1, "a1"),
        (Square::B1, "b1"),
        (Square::C1, "c1"),
        (Square::D1, "d1"),
        (Square::E1, "e1"),
        (Square::F1, "f1"),
        (Square::G1, "g1"),
        (Square::H1, "h1"),
        (Square::A2, "a2"),
        (Square::B2, "b2"),
        (Square::C2, "c2"),
        (Square::D2, "d2"),
        (Square::E2, "e2"),
        (Square::F2, "f2"),
        (Square::G2, "g2"),
        (Square::H2, "h2"),
        (Square::A3, "a3"),
        (Square::B3, "b3"),
        (Square::C3, "c3"),
        (Square::D3, "d3"),
        (Square::E3, "e3"),
        (Square::F3, "f3"),
        (Square::G3, "g3"),
        (Square::H3, "h3"),
        (Square::A4, "a4"),
        (Square::B4, "b4"),
        (Square::C4, "c4"),
        (Square::D4, "d4"),
        (Square::E4, "e4"),
        (Square::F4, "f4"),
        (Square::G4, "g4"),
        (Square::H4, "h4"),
        (Square::A5, "a5"),
        (Square::B5, "b5"),
        (Square::C5, "c5"),
        (Square::D5, "d5"),
        (Square::E5, "e5"),
        (Square::F5, "f5"),
        (Square::G5, "g5"),
        (Square::H5, "h5"),
        (Square::A6, "a6"),
        (Square::B6, "b6"),
        (Square::C6, "c6"),
        (Square::D6, "d6"),
        (Square::E6, "e6"),
        (Square::F6, "f6"),
        (Square::G6, "g6"),
        (Square::H6, "h6"),
        (Square::A7, "a7"),
        (Square::B7, "b7"),
        (Square::C7, "c7"),
        (Square::D7, "d7"),
        (Square::E7, "e7"),
        (Square::F7, "f7"),
        (Square::G7, "g7"),
        (Square::H7, "h7"),
        (Square::A8, "a8"),
        (Square::B8, "b8"),
        (Square::C8, "c8"),
        (Square::D8, "d8"),
        (Square::E8, "e8"),
        (Square::F8, "f8"),
        (Square::G8, "g8"),
        (Square::H8, "h8"),
    ];

    #[test]
    fn every_named_constant_is_the_square_of_its_name() {
        for (index, (square, name)) in NAMED.into_iter().enumerate() {
            assert_eq!(square, Square::ALL[index], "{name}");
            assert_eq!(square.to_string(), name);
            assert_eq!(name.parse::<Square>(), Ok(square));
        }
    }
}
