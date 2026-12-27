//! EPD: the four position fields of FEN, followed by operations (PGN standard, section 16.2).
//!
//! Test suites and position collections are written in EPD: a position without its clocks, then operations such as `bm Nf3;` or `id "BK.15";`. An [`Epd`] keeps the setup and the operations as read, so that it is written back unchanged; the clocks come from its `hmvc` and `fmvn` operations. What the other operations mean is left to the program that reads them.

use core::fmt::{self, Display, Formatter};
use core::num::NonZeroU32;
use core::str::FromStr;
use std::collections::BTreeSet;

use crate::fen::{read_number, read_position_fields, write_position_fields};
use crate::{FenSyntaxError, Position, Setup};

/// The most characters an opcode holds: a letter and up to fourteen more (section 16.2.4.1).
const LONGEST_OPCODE: usize = 15;

/// The most bytes a string operand holds between its quotes: "less than 256 bytes of data" (section 16.2.4.1).
const LONGEST_STRING: usize = 255;

/// An EPD record, read: the setup it describes and its operations, in the order read.
///
/// It cannot be changed once read, so its clocks always agree with its `hmvc` and `fmvn` operations. It owns its operations, so it is not `Copy`; reading EPD is not a hot path. Its `Display` writes the four fields, then the operations as stored, a record [`Epd::parse`] reads back equal.
///
/// ```
/// use judith::Epd;
///
/// let epd = Epd::parse(r#"4k3/8/8/8/8/8/4P3/4K3 w - - dm 3; id "BK.15"; hmvc 5;"#)?;
/// assert_eq!(epd.setup().halfmove_clock(), 5);
/// assert_eq!(epd.operations()[0].opcode(), "dm");
/// assert_eq!(epd.operations()[0].operands(), ["3"]);
/// assert_eq!(epd.operations()[1].operands(), [r#""BK.15""#]);
/// assert_eq!(epd.to_string(), r#"4k3/8/8/8/8/8/4P3/4K3 w - - dm 3; id "BK.15"; hmvc 5;"#);
/// # Ok::<(), judith::EpdSyntaxError>(())
/// ```
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Epd {
    setup: Setup,
    operations: Vec<Operation>,
}

/// An EPD operation: an opcode and its operands, each as read.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Operation {
    opcode: String,
    operands: Vec<String>,
}

impl Operation {
    /// The opcode, such as `bm` or `id`.
    #[must_use]
    pub fn opcode(&self) -> &str {
        &self.opcode
    }

    /// The operands, each as read: a string keeps its quotes.
    #[must_use]
    pub fn operands(&self) -> &[String] {
        &self.operands
    }
}

/// Why a text is not an EPD record: the first fault met, the separators of the four fields checked first, then the fields, then the operations from left to right.
#[non_exhaustive]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum EpdSyntaxError {
    /// One of the four fields shared with FEN is wrong, the record has fewer than four, or whitespace other than one space comes before or between them.
    Field(FenSyntaxError),
    /// Whitespace other than one space separates the operations from the four fields, from each other, an opcode from its operands, an operand from the next or from its `;`; or whitespace follows the four fields or the last operation. Read leniently, spaces and tabs are allowed there, and any other whitespace is this fault.
    Spacing,
    /// An opcode is not a letter followed by up to 14 letters, digits or underscores.
    Opcode,
    /// An operand holds a character other than printing ASCII, a space allowed only inside a string; or a string is followed by a character other than whitespace or `;`. An operand that does not start with a quote is a run of printing characters, quotes included: "a non-string operand is a set of contiguous non-white space printing characters" (section 16.2.4.1).
    Operand,
    /// A string operand has no closing quote, whatever it holds.
    UnterminatedString,
    /// A string operand holds 256 bytes or more between its quotes.
    StringLength,
    /// An operation is not ended by `;`.
    MissingSemicolon,
    /// The `hmvc` operation does not hold one number of decimal digits from 0 to 4294967295.
    HalfmoveClock,
    /// The `fmvn` operation does not hold one number of decimal digits from 1 to 4294967295.
    FullmoveNumber,
    /// An opcode appears a second time; "any given opcode appears at most once per EPD record" (section 16.2.4.1).
    DuplicateOpcode,
}

impl Display for EpdSyntaxError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            EpdSyntaxError::Field(FenSyntaxError::Whitespace) => {
                "the four fields of an EPD record are separated by single spaces, with none before them"
            }
            EpdSyntaxError::Spacing => {
                "the operations of an EPD record are separated from the fields, from each other and within themselves by single spaces, with none after"
            }
            EpdSyntaxError::Field(_) => "the four fields of the EPD record are not those of a FEN",
            EpdSyntaxError::Opcode => "an opcode is a letter followed by up to 14 letters, digits or underscores",
            EpdSyntaxError::Operand => "an operand is a run of printing characters, or a string between quotes",
            EpdSyntaxError::UnterminatedString => "a string operand has no closing quote",
            EpdSyntaxError::StringLength => "a string operand holds 256 bytes or more; it must hold fewer",
            EpdSyntaxError::MissingSemicolon => "an operation is not ended by ';'",
            EpdSyntaxError::HalfmoveClock => "hmvc takes one number from 0 to 4294967295",
            EpdSyntaxError::FullmoveNumber => "fmvn takes one number from 1 to 4294967295",
            EpdSyntaxError::DuplicateOpcode => "an opcode appears more than once",
        })
    }
}

impl core::error::Error for EpdSyntaxError {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            EpdSyntaxError::Field(error) => Some(error),
            _ => None,
        }
    }
}

impl From<FenSyntaxError> for EpdSyntaxError {
    fn from(error: FenSyntaxError) -> EpdSyntaxError {
        EpdSyntaxError::Field(error)
    }
}

impl Epd {
    /// Reads an EPD record as the PGN standard writes it (sections 16.2.3 and 16.2.4): the four fields of FEN, then any operations, all separated by single spaces, nothing before or after.
    ///
    /// The setup takes its halfmove clock from `hmvc` and its fullmove number from `fmvn`, or else 0 and 1. Only the syntax is checked; [`crate::Position::from_setup`] checks the setup.
    ///
    /// # Errors
    ///
    /// The [`EpdSyntaxError`] of the first fault met.
    ///
    /// ```
    /// use judith::{Epd, EpdSyntaxError, FenSyntaxError};
    ///
    /// let epd = Epd::parse("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 fmvn 1;")?;
    /// assert_eq!(epd.setup().fullmove_number().get(), 1);
    ///
    /// assert_eq!(Epd::parse("8/8/8/8/8/8/8 w - -"), Err(EpdSyntaxError::Field(FenSyntaxError::RankCount)));
    /// assert_eq!(Epd::parse("8/8/8/8/8/8/8/8 w - - dm 3"), Err(EpdSyntaxError::MissingSemicolon));
    /// # Ok::<(), EpdSyntaxError>(())
    /// ```
    pub fn parse(text: &str) -> Result<Epd, EpdSyntaxError> {
        read(text.as_bytes(), Spacing::Strict)
    }

    /// Reads an EPD record as [`Epd::parse`] does, accepting also loose whitespace, as programs often write it: spaces and tabs, any number of them, before, between and after the fields, the operations and the operands.
    ///
    /// Nothing else is loosened: the inside of a string, a line break, a repeated opcode and `fmvn 0` are read as strictly. So every record read is written back as one [`Epd::parse`] reads equal. The castling rights and en passant square the board contradicts are dropped when the setup becomes a position, by [`crate::Position::from_setup_lenient`].
    ///
    /// # Errors
    ///
    /// The [`EpdSyntaxError`] of the first fault met.
    ///
    /// ```
    /// use judith::Epd;
    ///
    /// let epd = Epd::parse_lenient("4k3/8/8/8/8/8/4P3/4K3\tw - -  dm 3 ;id \"BK.15\"; \t")?;
    /// assert_eq!(epd.to_string(), r#"4k3/8/8/8/8/8/4P3/4K3 w - - dm 3; id "BK.15";"#);
    /// # Ok::<(), judith::EpdSyntaxError>(())
    /// ```
    pub fn parse_lenient(text: &str) -> Result<Epd, EpdSyntaxError> {
        read(text.as_bytes(), Spacing::Lenient)
    }

    /// The setup: the four fields, and the clocks of `hmvc` and `fmvn`, or else 0 and 1.
    #[must_use]
    pub const fn setup(&self) -> &Setup {
        &self.setup
    }

    /// The operations, in the order read.
    #[must_use]
    pub fn operations(&self) -> &[Operation] {
        &self.operations
    }
}

impl Display for Epd {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write_position_fields(&self.setup, formatter)?;
        for operation in &self.operations {
            write!(formatter, " {}", operation.opcode)?;
            for operand in &operation.operands {
                write!(formatter, " {operand}")?;
            }
            formatter.write_str(";")?;
        }
        Ok(())
    }
}

impl FromStr for Epd {
    type Err = EpdSyntaxError;

    /// Reads an EPD record, as [`Epd::parse`] does.
    fn from_str(text: &str) -> Result<Epd, EpdSyntaxError> {
        Epd::parse(text)
    }
}

impl Setup {
    /// The setup as the four fields of an EPD record, without operations: its clocks are not written (PGN standard, section 16.2.3).
    ///
    /// The result borrows nothing and writes without allocating; [`Epd::parse`] reads it back with the clocks at 0 and 1.
    ///
    /// ```
    /// use judith::Setup;
    ///
    /// assert_eq!(Setup::starting().epd().to_string(), "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq -");
    /// ```
    #[must_use]
    pub fn epd(&self) -> impl Display + use<> {
        PositionFields(*self)
    }
}

impl Position {
    /// The position as the four fields of an EPD record, as [`Setup::epd`] writes them.
    #[must_use]
    pub fn epd(&self) -> impl Display + use<> {
        self.into_setup().epd()
    }

    /// The position as the four fields of an EPD record, with its en passant square only when a pawn of the side to move can take there legally, and `-` otherwise: the first four fields of [`Position::fen_with_legal_en_passant`], which says how this departs from the PGN standard (decision 0013).
    ///
    /// ```
    /// use judith::Position;
    ///
    /// let position = Position::from_fen("4k3/8/8/3p4/8/8/8/4K3 w - d6 0 2")?;
    /// assert_eq!(position.epd().to_string(), "4k3/8/8/3p4/8/8/8/4K3 w - d6");
    /// assert_eq!(position.epd_with_legal_en_passant().to_string(), "4k3/8/8/3p4/8/8/8/4K3 w - -");
    /// # Ok::<(), judith::FenError>(())
    /// ```
    #[must_use]
    pub fn epd_with_legal_en_passant(&self) -> impl Display + use<> {
        self.setup_with_legal_en_passant().epd()
    }
}

/// The four fields of a setup, written as EPD and FEN share them.
struct PositionFields(Setup);

impl Display for PositionFields {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write_position_fields(&self.0, formatter)
    }
}

/// Whether `byte` is ASCII whitespace, the vertical tab included.
const fn is_whitespace(byte: u8) -> bool {
    byte.is_ascii_whitespace() || byte == 0x0B
}

/// How a record separates its tokens: by single spaces, as the standard writes it, or by runs of spaces and tabs.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Spacing {
    Strict,
    Lenient,
}

/// Whether `byte` separates the tokens of a record.
const fn is_blank(spacing: Spacing, byte: u8) -> bool {
    byte == b' ' || (matches!(spacing, Spacing::Lenient) && byte == b'\t')
}

/// Reads a record from left to right.
struct Reader<'text> {
    text: &'text [u8],
    at: usize,
    spacing: Spacing,
}

impl<'text> Reader<'text> {
    fn peek(&self) -> Option<u8> {
        self.text.get(self.at).copied()
    }

    fn strict(&self) -> bool {
        self.spacing == Spacing::Strict
    }

    /// Skips the blanks at the reading point and counts them.
    fn skip_blanks(&mut self) -> usize {
        let start = self.at;
        while self.peek().is_some_and(|byte| is_blank(self.spacing, byte)) {
            self.at += 1;
        }
        self.at - start
    }

    /// Reads up to the next whitespace, or also the next `;` when `at_semicolon`, or to the end.
    fn token(&mut self, at_semicolon: bool) -> &'text [u8] {
        let start = self.at;
        while self
            .peek()
            .is_some_and(|byte| !(is_whitespace(byte) || (at_semicolon && byte == b';')))
        {
            self.at += 1;
        }
        &self.text[start..self.at]
    }

    /// Reads the four fields and their separators, then the fields themselves. A field ends at any whitespace; whitespace other than a blank, or blanks other than one space when read strictly, is a fault of the separators: of the fields before and between them, of the operations after the last.
    fn fields(&mut self) -> Result<Setup, EpdSyntaxError> {
        let mut fields = [&self.text[..0]; 4];
        for (index, field) in fields.iter_mut().enumerate() {
            let blanks = self.skip_blanks();
            match self.peek() {
                None if self.strict() && blanks > 0 => return Err(EpdSyntaxError::Field(FenSyntaxError::Whitespace)),
                None => return Err(EpdSyntaxError::Field(FenSyntaxError::FieldCount)),
                Some(byte) if is_whitespace(byte) || (self.strict() && blanks != usize::from(index > 0)) => {
                    return Err(EpdSyntaxError::Field(FenSyntaxError::Whitespace));
                }
                Some(_) => *field = self.token(false),
            }
        }
        Ok(read_position_fields(fields)?)
    }

    /// Skips the blanks before a token, and refuses them as `Spacing` unless they are one space, or any number when read leniently.
    fn separator(&mut self) -> Result<(), EpdSyntaxError> {
        let blanks = self.skip_blanks();
        match self.peek() {
            Some(byte) if is_whitespace(byte) => Err(EpdSyntaxError::Spacing),
            Some(_) if self.strict() && blanks != 1 => Err(EpdSyntaxError::Spacing),
            _ => Ok(()),
        }
    }

    /// Reads one operation, up to and with its `;`; an opcode already in `seen` is refused before its operands are read.
    fn operation(
        &mut self,
        seen: &mut BTreeSet<&'text [u8]>,
    ) -> Result<(&'text [u8], Vec<&'text [u8]>), EpdSyntaxError> {
        let opcode = self.token(true);
        let valid = opcode.first().is_some_and(u8::is_ascii_alphabetic)
            && opcode.len() <= LONGEST_OPCODE
            && opcode.iter().all(|&byte| byte.is_ascii_alphanumeric() || byte == b'_');
        if !valid {
            return Err(EpdSyntaxError::Opcode);
        }
        if !seen.insert(opcode) {
            return Err(EpdSyntaxError::DuplicateOpcode);
        }
        let mut operands = Vec::new();
        loop {
            match self.peek() {
                None => return Err(EpdSyntaxError::MissingSemicolon),
                Some(b';') => {
                    self.at += 1;
                    return Ok((opcode, operands));
                }
                Some(_) => {}
            }
            self.separator()?;
            match self.peek() {
                None => return Err(EpdSyntaxError::MissingSemicolon),
                Some(b';') if self.strict() => return Err(EpdSyntaxError::Spacing),
                Some(b';') => {}
                Some(_) => operands.push(self.operand()?),
            }
        }
    }

    /// Reads one operand: a string between quotes, or a run of printing characters.
    fn operand(&mut self) -> Result<&'text [u8], EpdSyntaxError> {
        let start = self.at;
        if self.peek() != Some(b'"') {
            let operand = self.token(true);
            if !operand.iter().all(u8::is_ascii_graphic) {
                return Err(EpdSyntaxError::Operand);
            }
            return Ok(operand);
        }
        let rest = &self.text[start + 1..];
        let length = rest
            .iter()
            .position(|&byte| byte == b'"')
            .ok_or(EpdSyntaxError::UnterminatedString)?;
        if !rest[..length]
            .iter()
            .all(|&byte| byte.is_ascii_graphic() || byte == b' ')
        {
            return Err(EpdSyntaxError::Operand);
        }
        if length > LONGEST_STRING {
            return Err(EpdSyntaxError::StringLength);
        }
        self.at = start + length + 2;
        match self.peek() {
            None | Some(b';') => {}
            Some(byte) if is_blank(self.spacing, byte) => {}
            Some(byte) if is_whitespace(byte) => return Err(EpdSyntaxError::Spacing),
            Some(_) => return Err(EpdSyntaxError::Operand),
        }
        Ok(&self.text[start..self.at])
    }
}

/// The text of bytes already checked to be ASCII.
fn ascii_text(bytes: &[u8]) -> String {
    bytes.iter().map(|&byte| char::from(byte)).collect()
}

/// Reads a record: the four fields, then each operation, the clocks set by `hmvc` and `fmvn`.
fn read(text: &[u8], spacing: Spacing) -> Result<Epd, EpdSyntaxError> {
    let mut reader = Reader { text, at: 0, spacing };
    let mut setup = reader.fields()?;
    let mut operations = Vec::new();
    let mut seen = BTreeSet::new();
    loop {
        let blanks = reader.skip_blanks();
        match reader.peek() {
            None if blanks == 0 || !reader.strict() => break,
            None => return Err(EpdSyntaxError::Spacing),
            Some(byte) if is_whitespace(byte) || (reader.strict() && blanks != 1) => {
                return Err(EpdSyntaxError::Spacing);
            }
            Some(_) => {}
        }
        let (opcode, operands) = reader.operation(&mut seen)?;
        match opcode {
            b"hmvc" => setup.set_halfmove_clock(single_number(&operands).ok_or(EpdSyntaxError::HalfmoveClock)?),
            b"fmvn" => {
                let number = single_number(&operands).and_then(NonZeroU32::new);
                setup.set_fullmove_number(number.ok_or(EpdSyntaxError::FullmoveNumber)?);
            }
            _ => {}
        }
        operations.push(Operation {
            opcode: ascii_text(opcode),
            operands: operands.iter().map(|operand| ascii_text(operand)).collect(),
        });
    }
    Ok(Epd { setup, operations })
}

/// The number of an operation that takes exactly one operand of decimal digits within `u32`.
fn single_number(operands: &[&[u8]]) -> Option<u32> {
    match operands {
        [operand] => read_number(operand),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use core::num::NonZeroU32;

    use super::{Epd, EpdSyntaxError};
    use crate::random::Xorshift;
    use crate::{FenSyntaxError, Position, Rank, Setup};

    /// The four fields of the five FENs of the PGN standard, section 16.1.4.
    const STANDARD_POSITIONS: [&str; 5] = [
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq -",
        "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3",
        "rnbqkbnr/pp1ppppp/8/2p5/4P3/8/PPPP1PPP/RNBQKBNR w KQkq c6",
        "rnbqkbnr/pp1ppppp/8/2p5/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq -",
        "4k3/8/8/8/8/8/4P3/4K3 w - -",
    ];

    /// Operations built from the opcodes and operand examples of the PGN standard, section 16.2.5: `dm 3;`, the `id` operands `"BK.15"` and `"WCSAC.0757"`, `draw_offer` with no operand, `noop` with operands of any type, a `c0` comment string, the clocks.
    const OPERATIONS: [&str; 7] = [
        "dm 3;",
        "id \"BK.15\";",
        "id \"WCSAC.0757\";",
        "draw_offer;",
        "noop a \"b c\" -1;",
        "c0 \"a; b\";",
        "fmvn 39; hmvc 5;",
    ];

    /// Every standard position alone, with each operation, and with five operations together.
    fn valid_records() -> Vec<String> {
        let mut records = Vec::new();
        for position in STANDARD_POSITIONS {
            records.push(position.to_owned());
            for operation in OPERATIONS {
                records.push(format!("{position} {operation}"));
            }
            let together = [
                OPERATIONS[0],
                OPERATIONS[1],
                OPERATIONS[3],
                OPERATIONS[4],
                OPERATIONS[5],
            ]
            .join(" ");
            records.push(format!("{position} {together}"));
        }
        records
    }

    fn rejected(text: &str) -> Option<EpdSyntaxError> {
        Epd::parse(text).err()
    }

    /// The opcodes and operands of a record, as read.
    fn listed(epd: &Epd) -> Vec<(String, Vec<String>)> {
        epd.operations()
            .iter()
            .map(|operation| (operation.opcode().to_owned(), operation.operands().to_vec()))
            .collect()
    }

    const KINGS: &str = "4k3/8/8/8/8/8/4P3/4K3 w - -";

    #[test]
    fn the_standard_records_are_read_and_written_back_byte_for_byte() {
        for record in valid_records() {
            assert_eq!(
                Epd::parse(&record).map(|epd| epd.to_string()),
                Ok(record.clone()),
                "{record}"
            );
        }
    }

    #[test]
    fn the_four_fields_give_a_setup_with_clocks_at_0_and_1() {
        for position in STANDARD_POSITIONS {
            let expected = Setup::from_fen(&format!("{position} 0 1")).unwrap();
            assert_eq!(Epd::parse(position).map(|epd| *epd.setup()), Ok(expected), "{position}");
            assert_eq!(Epd::parse(position).map(|epd| epd.operations().len()), Ok(0));
        }
    }

    #[test]
    fn hmvc_and_fmvn_set_the_clocks() {
        let epd = Epd::parse(&format!("{KINGS} fmvn 39; hmvc 5;")).unwrap();
        assert_eq!(*epd.setup(), Setup::from_fen(&format!("{KINGS} 5 39")).unwrap());
        assert_eq!(
            listed(&epd),
            [
                ("fmvn".to_owned(), vec!["39".to_owned()]),
                ("hmvc".to_owned(), vec!["5".to_owned()])
            ]
        );
        let largest = Epd::parse(&format!("{KINGS} hmvc 4294967295; fmvn 4294967295;")).unwrap();
        assert_eq!(largest.setup().halfmove_clock(), u32::MAX);
        assert_eq!(largest.setup().fullmove_number().get(), u32::MAX);
    }

    #[test]
    fn operands_are_kept_as_read_a_string_with_its_quotes() {
        let epd = Epd::parse(&format!("{KINGS} noop a \"b c\" -1; c0 \"a; b\"; draw_offer;")).unwrap();
        let expected = [
            (
                "noop".to_owned(),
                vec!["a".to_owned(), "\"b c\"".to_owned(), "-1".to_owned()],
            ),
            ("c0".to_owned(), vec!["\"a; b\"".to_owned()]),
            ("draw_offer".to_owned(), vec![]),
        ];
        assert_eq!(listed(&epd), expected);
        let empty = Epd::parse(&format!("{KINGS} c0 \"\";")).unwrap();
        assert_eq!(listed(&empty), [("c0".to_owned(), vec!["\"\"".to_owned()])]);
    }

    #[test]
    fn an_opcode_is_a_letter_then_up_to_14_letters_digits_or_underscores() {
        for opcode in ["a", "Z", "c0", "draw_offer", "Private_9", "abcdefghijklmno"] {
            assert!(Epd::parse(&format!("{KINGS} {opcode};")).is_ok(), "{opcode}");
        }
        for opcode in ["abcdefghijklmnop", "1a", "_a", "a-b", "a.b", "é", "a\"b"] {
            assert_eq!(
                rejected(&format!("{KINGS} {opcode};")),
                Some(EpdSyntaxError::Opcode),
                "{opcode}"
            );
        }
        assert_eq!(rejected(&format!("{KINGS} ;")), Some(EpdSyntaxError::Opcode));
    }

    #[test]
    fn an_operand_is_a_run_of_printing_characters_or_a_string() {
        for operand in [
            "\"a\"b",
            "é",
            "\"é\"",
            "\"a\tb\"",
            "a\u{0}b",
            "a\u{7f}b",
            "\"a\u{0}b\"",
            "\"a\u{7f}b\"",
        ] {
            assert_eq!(
                rejected(&format!("{KINGS} noop {operand};")),
                Some(EpdSyntaxError::Operand),
                "{operand}"
            );
        }
        assert_eq!(
            rejected(&format!("{KINGS} c0 \"abc;")),
            Some(EpdSyntaxError::UnterminatedString)
        );
        assert_eq!(
            rejected(&format!("{KINGS} c0 \"abc; dm 3;")),
            Some(EpdSyntaxError::UnterminatedString)
        );
    }

    #[test]
    fn a_string_holds_fewer_than_256_bytes() {
        let longest = format!("{KINGS} c0 \"{}\";", "a".repeat(255));
        assert_eq!(Epd::parse(&longest).map(|epd| epd.to_string()), Ok(longest.clone()));
        assert_eq!(
            rejected(&format!("{KINGS} c0 \"{}\";", "a".repeat(256))),
            Some(EpdSyntaxError::StringLength)
        );
    }

    #[test]
    fn each_operation_ends_with_a_semicolon() {
        for operations in ["dm 3", "draw_offer", "id \"x\"", "dm 3; id \"x\""] {
            assert_eq!(
                rejected(&format!("{KINGS} {operations}")),
                Some(EpdSyntaxError::MissingSemicolon),
                "{operations}"
            );
        }
    }

    #[test]
    fn hmvc_takes_one_number_and_fmvn_one_positive_number() {
        for operands in ["", " 1 2", " -1", " +1", " x", " 4294967296", " \"5\"", " 1.0"] {
            assert_eq!(
                rejected(&format!("{KINGS} hmvc{operands};")),
                Some(EpdSyntaxError::HalfmoveClock),
                "{operands}"
            );
        }
        for operands in ["", " 0", " 1 2", " -1", " +1", " x", " 4294967296", " \"5\""] {
            assert_eq!(
                rejected(&format!("{KINGS} fmvn{operands};")),
                Some(EpdSyntaxError::FullmoveNumber),
                "{operands}"
            );
        }
    }

    /// "Any given opcode appears at most once per EPD record" (PGN standard, section 16.2.4.1).
    #[test]
    fn an_opcode_appears_at_most_once() {
        for operations in [
            "id \"a\"; id \"b\";",
            "hmvc 1; hmvc 2;",
            "fmvn 1; fmvn 1;",
            "dm 3; draw_offer; dm 3;",
            "id \"a\"; id \"b",
            "dm 3; dm 4",
            "dm 3; dm 4  ;",
        ] {
            assert_eq!(
                rejected(&format!("{KINGS} {operations}")),
                Some(EpdSyntaxError::DuplicateOpcode),
                "{operations}"
            );
        }
        assert!(
            Epd::parse(&format!("{KINGS} c0 \"a\"; c1 \"a\"; C0 \"a\";")).is_ok(),
            "opcodes differ by a character or a case"
        );
    }

    #[test]
    fn the_four_fields_are_read_as_fen_reads_them() {
        let cases = [
            (
                "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq",
                FenSyntaxError::FieldCount,
            ),
            ("", FenSyntaxError::FieldCount),
            ("8/8/8/8/8/8/8 w - -", FenSyntaxError::RankCount),
            ("8/8/8/8/8/8/8/8 x - -", FenSyntaxError::SideToMove),
            ("8/8/8/8/8/8/8/8 w QK -", FenSyntaxError::CastlingRights),
            ("8/8/8/8/8/8/8/8 w - e4", FenSyntaxError::EnPassantSquare),
            ("8/8/8/8/8/8/8/7 w - -", FenSyntaxError::RankLength(Rank::First)),
            ("8/8/8/8/8/8/8/7x w - -", FenSyntaxError::PieceCharacter),
            ("8/8/8/8/8/8/8/44 w - -", FenSyntaxError::AdjacentDigits),
        ];
        for (text, error) in cases {
            assert_eq!(rejected(text), Some(EpdSyntaxError::Field(error)), "{text}");
        }
        let counters = rejected("8/8/8/8/8/8/8/8 w - - 0 1");
        assert_eq!(
            counters,
            Some(EpdSyntaxError::Opcode),
            "the counters of a FEN are not an operation"
        );
    }

    #[test]
    fn the_four_fields_are_separated_by_single_spaces() {
        for text in [
            format!(" {KINGS}"),
            "4k3/8/8/8/8/8/4P3/4K3  w - -".to_owned(),
            "4k3/8/8/8/8/8/4P3/4K3\tw - -".to_owned(),
            format!("\t{KINGS}"),
            " ".to_owned(),
            "8/8/8/8/8/8/8/8 w - ".to_owned(),
            "8/8/8/8/8/8/8/8 w -  ".to_owned(),
        ] {
            assert_eq!(
                rejected(&text),
                Some(EpdSyntaxError::Field(FenSyntaxError::Whitespace)),
                "{text:?}"
            );
        }
    }

    #[test]
    fn the_operations_are_separated_by_single_spaces() {
        for text in [
            format!("{KINGS} "),
            format!("{KINGS}  dm 3;"),
            format!("{KINGS} dm  3;"),
            format!("{KINGS} dm 3 ;"),
            format!("{KINGS} dm 3;  draw_offer;"),
            format!("{KINGS} dm 3;draw_offer;"),
            format!("{KINGS} dm\t3;"),
            format!("{KINGS} dm 3; "),
            format!("{KINGS} dm 3;\n"),
            format!("{KINGS} c0 \"a\"\t;"),
            format!("{KINGS} c0 \"a\"\n"),
            format!("{KINGS}\n"),
            format!("{KINGS}\r\n"),
            format!("{KINGS}\tdm 3;"),
        ] {
            assert_eq!(rejected(&text), Some(EpdSyntaxError::Spacing), "{text:?}");
        }
    }

    #[test]
    fn the_first_error_is_reported() {
        assert_eq!(
            rejected("8/8/8/8/8/8/8/8 x - - 1x;"),
            Some(EpdSyntaxError::Field(FenSyntaxError::SideToMove))
        );
        assert_eq!(
            rejected("8/8/8/8/8/8/8/8 x - -\tdm 3;"),
            Some(EpdSyntaxError::Field(FenSyntaxError::SideToMove))
        );
        assert_eq!(rejected(&format!("{KINGS} 1x; hmvc -1;")), Some(EpdSyntaxError::Opcode));
        assert_eq!(
            rejected(&format!("{KINGS} hmvc -1; 1x;")),
            Some(EpdSyntaxError::HalfmoveClock)
        );
        assert_eq!(
            rejected("8/8/8/8/8/8/8/8 x - -  dm 3;"),
            Some(EpdSyntaxError::Field(FenSyntaxError::SideToMove)),
            "the four fields come first"
        );
    }

    #[test]
    fn each_error_says_what_is_wrong() {
        use core::error::Error;
        assert_eq!(
            EpdSyntaxError::StringLength.to_string(),
            "a string operand holds 256 bytes or more; it must hold fewer"
        );
        assert_eq!(
            EpdSyntaxError::Spacing.to_string(),
            "the operations of an EPD record are separated from the fields, from each other and within themselves by single spaces, with none after"
        );
        assert!(EpdSyntaxError::Spacing.source().is_none());
        assert_eq!(
            EpdSyntaxError::Field(FenSyntaxError::RankCount).to_string(),
            "the four fields of the EPD record are not those of a FEN"
        );
        let field = EpdSyntaxError::Field(FenSyntaxError::SideToMove);
        assert_eq!(
            field.source().map(ToString::to_string),
            Some(FenSyntaxError::SideToMove.to_string())
        );
        assert!(EpdSyntaxError::Opcode.source().is_none());
    }

    /// Hostile input returns an error or a record; none of it panics or slices a character.
    #[test]
    fn broken_and_hostile_input_is_refused() {
        for record in valid_records() {
            for end in 0..record.len() {
                let _ = Epd::parse(&record[..end]);
            }
            for index in 0..record.len() {
                for replacement in ["é", "♔"] {
                    let broken = format!("{}{replacement}{}", &record[..index], &record[index + 1..]);
                    assert!(Epd::parse(&broken).is_err(), "{broken:?}");
                }
            }
        }
        let mebibyte = 1 << 20;
        assert_eq!(
            rejected(&format!("{KINGS} c0 \"{}\";", "a".repeat(mebibyte))),
            Some(EpdSyntaxError::StringLength)
        );
        assert_eq!(
            rejected(&format!("{KINGS} c0 \"{}", "a".repeat(mebibyte))),
            Some(EpdSyntaxError::UnterminatedString)
        );
        let long_operand = format!("{KINGS} noop {};", "a".repeat(mebibyte));
        assert_eq!(
            Epd::parse(&long_operand).map(|epd| epd.to_string()),
            Ok(long_operand.clone())
        );
        let many: Vec<String> = (0..100_000).map(|index| format!("o{index};")).collect();
        let many_operations = format!("{KINGS} {}", many.join(" "));
        assert_eq!(
            Epd::parse(&many_operations).map(|epd| epd.operations().len()),
            Ok(100_000)
        );
        let repeated = format!("{KINGS} {} o0;", many.join(" "));
        assert_eq!(rejected(&repeated), Some(EpdSyntaxError::DuplicateOpcode));
        assert_eq!(
            rejected(&format!("{KINGS} {}", "noop ".repeat(mebibyte / 5))),
            Some(EpdSyntaxError::MissingSemicolon)
        );
    }

    fn lenient(text: &str) -> Result<String, EpdSyntaxError> {
        Epd::parse_lenient(text).map(|epd| epd.to_string())
    }

    #[test]
    fn the_lenient_reader_accepts_loose_spaces_and_tabs() {
        let regular = format!("{KINGS} dm 3; noop a \"b  c\" -1; draw_offer;");
        for text in [
            "4k3/8/8/8/8/8/4P3/4K3\tw  -\t - dm 3; noop a \"b  c\" -1; draw_offer;".to_owned(),
            format!(" \t {KINGS}   dm\t3;noop  a \t \"b  c\"   -1 ;  draw_offer ; \t"),
            format!("{KINGS} dm 3 ; noop a \"b  c\" -1;draw_offer;"),
        ] {
            assert_eq!(lenient(&text), Ok(regular.clone()), "{text:?}");
            assert!(
                matches!(
                    rejected(&text),
                    Some(EpdSyntaxError::Field(FenSyntaxError::Whitespace) | EpdSyntaxError::Spacing)
                ),
                "{text:?}"
            );
        }
        let tab_inside = format!("{KINGS} c0 \"a\tb\";");
        assert_eq!(
            lenient(&tab_inside),
            Err(EpdSyntaxError::Operand),
            "the inside of a string is not loosened"
        );
        assert_eq!(lenient(&format!("{KINGS}\t")), Ok(KINGS.to_owned()));
    }

    #[test]
    fn the_lenient_reader_refuses_repeats_too() {
        for operations in ["id \"a\"; id \"b\";", "hmvc 1; hmvc 2;", "fmvn 1; fmvn 1;"] {
            assert_eq!(
                Epd::parse_lenient(&format!("{KINGS}  {operations}")).err(),
                Some(EpdSyntaxError::DuplicateOpcode),
                "{operations}"
            );
        }
    }

    #[test]
    fn the_lenient_reader_repairs_nothing_else() {
        let refused = |text: &str| Epd::parse_lenient(text).err();
        assert_eq!(
            refused("8/8/8/8/8/8/8 w - -"),
            Some(EpdSyntaxError::Field(FenSyntaxError::RankCount))
        );
        assert_eq!(refused(" \t "), Some(EpdSyntaxError::Field(FenSyntaxError::FieldCount)));
        assert_eq!(
            refused(&format!("{KINGS} dm 3")),
            Some(EpdSyntaxError::MissingSemicolon)
        );
        assert_eq!(
            refused(&format!("{KINGS} dm 3 \t")),
            Some(EpdSyntaxError::MissingSemicolon)
        );
        assert_eq!(refused(&format!("{KINGS} 1x;")), Some(EpdSyntaxError::Opcode));
        assert_eq!(
            refused(&format!("{KINGS} hmvc +1;")),
            Some(EpdSyntaxError::HalfmoveClock)
        );
        assert_eq!(
            refused(&format!("{KINGS} c0 \"{}\";", "a".repeat(256))),
            Some(EpdSyntaxError::StringLength)
        );
        assert_eq!(refused(&format!("{KINGS} c0 \"é\";")), Some(EpdSyntaxError::Operand));
        assert_eq!(
            refused(&format!("{KINGS} dm 3;\n")),
            Some(EpdSyntaxError::Spacing),
            "a line break is not a blank"
        );
    }

    #[test]
    fn both_readers_agree_on_valid_records_and_the_lenient_one_refuses_hostile_input() {
        for record in valid_records() {
            assert_eq!(Epd::parse_lenient(&record), Epd::parse(&record), "{record}");
            for end in 0..record.len() {
                let _ = Epd::parse_lenient(&record[..end]);
            }
            for index in 0..record.len() {
                let broken = format!("{}é{}", &record[..index], &record[index + 1..]);
                assert!(Epd::parse_lenient(&broken).is_err(), "{broken:?}");
            }
        }
        let mebibyte = 1 << 20;
        assert_eq!(
            lenient(&format!("{KINGS}{}", " \t".repeat(mebibyte))),
            Ok(KINGS.to_owned())
        );
        let spread = format!("{KINGS} noop{};", " \t a".repeat(mebibyte / 4));
        assert_eq!(
            Epd::parse_lenient(&spread).map(|epd| epd.operations()[0].operands().len()),
            Ok(mebibyte / 4)
        );
    }

    #[test]
    fn setups_and_positions_write_their_four_fields() {
        for (position, counters) in STANDARD_POSITIONS.into_iter().zip(["0 1", "0 1", "0 2", "1 2", "5 39"]) {
            let fen = format!("{position} {counters}");
            let setup = Setup::from_fen(&fen).unwrap();
            assert_eq!(setup.epd().to_string(), position);
            assert_eq!(
                Position::from_fen(&fen).map(|position| position.epd().to_string()),
                Ok(position.to_owned())
            );
            let mut without_clocks = setup;
            without_clocks.set_halfmove_clock(0);
            without_clocks.set_fullmove_number(NonZeroU32::MIN);
            assert_eq!(
                Epd::parse(&setup.epd().to_string()).map(|epd| *epd.setup()),
                Ok(without_clocks)
            );
        }
    }

    /// `record` with one byte replaced, inserted or removed, the byte drawn from those records are made of, blanks included.
    fn mutated(record: &str, generator: &mut Xorshift) -> String {
        const ALPHABET: &[u8] = b" \t\t  ;;\"\"dmoc0_ab3-+/8kKwqQ";
        let mut bytes = record.as_bytes().to_vec();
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

    /// Whatever either reader accepts is written as a record the strict reader reads back equal.
    #[test]
    fn every_record_read_is_written_back_readable() {
        let records = valid_records();
        let mut generator = Xorshift::new(0xE9D0_5EED_0000_0008);
        let (mut strict_accepted, mut lenient_accepted) = (0, 0);
        for _ in 0..20_000 {
            let mut text = records[generator.below(records.len())].clone();
            for _ in 0..=generator.below(3) {
                text = mutated(&text, &mut generator);
            }
            if let Ok(epd) = Epd::parse(&text) {
                strict_accepted += 1;
                assert_eq!(epd.to_string(), text, "{text:?}");
            }
            if let Ok(epd) = Epd::parse_lenient(&text) {
                lenient_accepted += 1;
                assert_eq!(Epd::parse(&epd.to_string()), Ok(epd), "{text:?}");
            }
        }
        assert!(
            strict_accepted > 1_000 && lenient_accepted > strict_accepted,
            "{strict_accepted} {lenient_accepted}"
        );
    }

    /// "A non-string operand is a set of contiguous non-white space printing characters" (PGN standard, section 16.2.4.1): a quote included, after the first.
    #[test]
    fn an_operand_holds_any_printing_character_after_its_first() {
        let text = format!("{KINGS} noop a\"b a\";");
        let epd = Epd::parse(&text).unwrap();
        assert_eq!(epd.operations()[0].operands(), ["a\"b", "a\""]);
        assert_eq!(epd.to_string(), text);
    }

    /// A quote ending or inside an operand that does not start with one is one of its printing characters (section 16.2.4.1), for both readers.
    #[test]
    fn a_quote_after_the_first_character_of_an_operand_is_kept() {
        for (text, operand) in [
            (format!("{KINGS} id BK.15\";"), "BK.15\""),
            (format!("{KINGS} noop a\"b;"), "a\"b"),
        ] {
            for read in [Epd::parse(&text), Epd::parse_lenient(&text)] {
                let epd = read.unwrap();
                assert_eq!(epd.operations()[0].operands(), [operand], "{text}");
                assert_eq!(epd.to_string(), text);
            }
        }
    }

    /// Whitespace after a string is a spacing fault or, read leniently, a separator; a string with no closing quote is unterminated before its characters are checked.
    #[test]
    fn what_follows_a_string_and_an_unterminated_string_are_their_own_faults() {
        let tab_after = format!("{KINGS} noop \"a\"\tb;");
        assert_eq!(rejected(&tab_after), Some(EpdSyntaxError::Spacing));
        assert_eq!(lenient(&tab_after), Ok(format!("{KINGS} noop \"a\" b;")));
        let unterminated = format!("{KINGS} noop \"é;");
        assert_eq!(rejected(&unterminated), Some(EpdSyntaxError::UnterminatedString));
        assert_eq!(
            Epd::parse_lenient(&unterminated).err(),
            Some(EpdSyntaxError::UnterminatedString)
        );
    }

    #[test]
    fn the_limits_of_opcodes_strings_and_clocks_are_kept_as_written() {
        for text in [
            format!("{KINGS} Abcdefghijklmn_;"),
            format!("{KINGS} c0 \"{}\";", " ".repeat(255)),
            format!("{KINGS} c0 \";\";"),
            format!("{KINGS} c0 \"\";"),
            format!("{KINGS} hmvc 007;"),
        ] {
            assert_eq!(Epd::parse(&text).map(|epd| epd.to_string()), Ok(text.clone()), "{text}");
        }
        assert_eq!(
            Epd::parse(&format!("{KINGS} hmvc 007;"))
                .unwrap()
                .setup()
                .halfmove_clock(),
            7
        );
    }

    #[test]
    fn a_line_break_or_carriage_return_is_a_spacing_fault_for_both_readers() {
        for text in [
            format!("{KINGS}\r"),
            format!("{KINGS}\r\n"),
            format!("{KINGS} dm 3;\r\n"),
            format!("{KINGS} dm\r3;"),
            format!("{KINGS} c0 \"a\"\r;"),
            format!("{KINGS} dm 3;\u{b}"),
        ] {
            assert_eq!(Epd::parse(&text).err(), Some(EpdSyntaxError::Spacing), "{text:?}");
            assert_eq!(
                Epd::parse_lenient(&text).err(),
                Some(EpdSyntaxError::Spacing),
                "{text:?}"
            );
        }
        let inside = "4k3/8/8/8/8/8/4P3/4K3\rw - -";
        assert_eq!(
            Epd::parse_lenient(inside).err(),
            Some(EpdSyntaxError::Field(FenSyntaxError::Whitespace))
        );
    }

    #[test]
    fn a_setup_writes_its_en_passant_square_and_a_lenient_position_the_square_it_keeps() {
        let setup = Setup::from_fen("4k3/8/8/8/8/8/8/4K3 w - e6 0 1").unwrap();
        assert_eq!(setup.epd().to_string(), "4k3/8/8/8/8/8/8/4K3 w - e6");
        let position = Position::from_setup_lenient(setup).unwrap();
        assert_eq!(position.epd().to_string(), "4k3/8/8/8/8/8/8/4K3 w - -");
    }

    /// The en passant square is written only when the capture is legal (FIDE Laws, Articles 3.7.4.1 and 3.9), and the four fields read back as written.
    #[test]
    fn an_epd_with_a_legal_en_passant_keeps_the_square_only_when_a_capture_is_legal() {
        for (reason, fen, expected) in [
            (
                "White takes",
                "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1",
                "4k3/8/8/3pP3/8/8/8/4K3 w - d6",
            ),
            (
                "Black takes, every castling right kept",
                "rnbqkbnr/ppp1pppp/8/8/3pP3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 3",
                "rnbqkbnr/ppp1pppp/8/8/3pP3/8/PPPP1PPP/RNBQKBNR b KQkq e3",
            ),
            (
                "no en passant square",
                "4k3/8/8/3pP3/8/8/8/4K3 w - - 7 31",
                "4k3/8/8/3pP3/8/8/8/4K3 w - -",
            ),
            (
                "no pawn beside the pushed pawn",
                "4k3/8/8/3p4/8/8/8/4K3 w - d6 0 1",
                "4k3/8/8/3p4/8/8/8/4K3 w - -",
            ),
            (
                "after 1. e4",
                "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1",
                "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq -",
            ),
            (
                "the capturer pinned on a diagonal",
                "4k3/6b1/8/3pP3/8/2K5/8/8 w - d6 0 1",
                "4k3/6b1/8/3pP3/8/2K5/8/8 w - -",
            ),
            (
                "both pawns leave the rank of the king and a rook",
                "8/8/8/K2pP2r/8/8/8/4k3 w - d6 0 1",
                "8/8/8/K2pP2r/8/8/8/4k3 w - -",
            ),
            (
                "two capturers, one pinned",
                "4k3/6b1/8/2PpP3/8/2K5/8/8 w - d6 0 1",
                "4k3/6b1/8/2PpP3/8/2K5/8/8 w - d6",
            ),
            (
                "taking the pawn that gives check",
                "8/8/8/3pP3/4K3/8/8/k7 w - d6 0 1",
                "8/8/8/3pP3/4K3/8/8/k7 w - d6",
            ),
            (
                "a check by another piece",
                "8/8/8/3pP3/8/8/8/r3K2k w - d6 0 1",
                "8/8/8/3pP3/8/8/8/r3K2k w - -",
            ),
            (
                "a double check",
                "8/8/8/3pP3/4K3/8/8/k3r3 w - d6 0 1",
                "8/8/8/3pP3/4K3/8/8/k3r3 w - -",
            ),
            (
                "the capturer pinned on a file",
                "4r1k1/8/8/3pP3/8/8/8/4K3 w - d6 0 1",
                "4r1k1/8/8/3pP3/8/8/8/4K3 w - -",
            ),
            (
                "a check the pushed pawn uncovered",
                "2b1k3/8/8/3pP3/6K1/8/8/8 w - d6 0 1",
                "2b1k3/8/8/3pP3/6K1/8/8/8 w - -",
            ),
            (
                "a capture on an edge file",
                "4k3/8/8/pP6/8/8/8/4K3 w - a6 0 1",
                "4k3/8/8/pP6/8/8/8/4K3 w - a6",
            ),
            (
                "a pawn of Black pinned on a diagonal",
                "8/8/2k5/8/3Pp3/8/6B1/4K3 b - d3 0 1",
                "8/8/2k5/8/3Pp3/8/6B1/4K3 b - -",
            ),
        ] {
            let position = Position::from_fen(fen).unwrap();
            assert_eq!(position.epd_with_legal_en_passant().to_string(), expected, "{reason}");
            let read = Epd::parse(expected).unwrap();
            assert_eq!(read.to_string(), expected, "{reason}");
            assert_eq!(
                read.setup().en_passant_square(),
                position.legal_en_passant_square(),
                "{reason}"
            );
        }
    }

    /// `FromStr` reads strictly, as `Epd::parse` does: the same records, and the same refusals, loose spacing among them.
    #[test]
    fn a_record_read_through_from_str_is_read_as_parse_reads_it() {
        for record in valid_records() {
            let read = record.parse::<Epd>();
            assert!(read.is_ok(), "{record}");
            assert_eq!(read, Epd::parse(&record), "{record}");
        }
        for refused in [
            "",
            "4k3/8/8/8/8/8/8 w - -",
            "4k3/8/8/8/8/8/8/4K3  w - -",
            "4k3/8/8/8/8/8/8/4K3 w - - dm 3",
        ] {
            let read = refused.parse::<Epd>();
            assert!(read.is_err(), "{refused}");
            assert_eq!(read, Epd::parse(refused), "{refused}");
        }
    }
}
