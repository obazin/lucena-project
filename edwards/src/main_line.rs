//! The main line of a game as text, and a hash of it (feature `line-hash`).
//!
//! [`main_line`] gives the moves a game was played with as one line of text: each move in UCI notation (`e2e4 e7e5 g1f3`), castling written as the king's two-square move, a promotion with a lowercase suffix. Copies of a game written with different notations, comments, variations, clocks or results give the same text. [`main_line_hash`] is the SHA-256 of that text after a prefix the caller chooses. `edwards/docs/main-line.md` is the full definition; in short:
//!
//! - The start of the game is an argument, [`GameStart`]: the standard position, or a position given as a FEN. A start other than the standard position is written before the moves, as its first four FEN fields.
//! - A main line that does not replay without doubt has no text ([`MainLineError`]): every token of the movetext is accounted for, and an ambiguous move is never guessed.
//!
//! The text depends only on the rules of chess, never on the internals of the move generator (in particular not on Zobrist constants), so that a change of the move generator changes no hash. The conformance suite in `edwards/tests/fixtures/main_line_cases.json` pins the behaviour.
//!
//! This module reads the PGN text itself instead of going through the [`Reader`](crate::Reader): the definition fixes how every token is read, and the text must not change with the leniency of a general reader.

use crate::fen_tag::read_fen_tag;
use crate::words::{Word, read_word};
use core::fmt;
use lucena::{FenError, Move, Position, SanError, Uci};
use sha2::{Digest, Sha256};

/// First four FEN fields of the standard starting position.
const STANDARD_START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq -";

/// The position a game starts from.
///
/// It is an argument of [`main_line`] and [`main_line_hash`], never read from
/// the game by them: a caller that reads only games from the standard position
/// says so, and one that reads any game takes the start from its tags with
/// [`GameStart::of_game`].
#[derive(Clone, Copy, Debug)]
pub enum GameStart {
    /// The standard starting position.
    Standard,
    /// A position given as a FEN.
    Fen(Position),
}

impl GameStart {
    /// The start a FEN gives, read as games write it: fields separated by
    /// whitespace or `_`, the missing ones after the placement taken as White
    /// to move, no castling right and no en passant square, the castling
    /// rights in any order or by the file of their rook. A FEN of the standard
    /// starting position, whatever its counters, is [`GameStart::Standard`].
    ///
    /// # Errors
    ///
    /// [`GameStartError::Fen`] when the text is not a FEN or its position is
    /// not legal.
    pub fn from_fen(fen: &str) -> Result<GameStart, GameStartError> {
        let position = read_fen_tag(fen).map_err(|error| GameStartError::Fen {
            fen: fen.trim().to_string(),
            error,
        })?;
        let start = GameStart::Fen(position);
        Ok(if start.is_standard() {
            GameStart::Standard
        } else {
            start
        })
    }

    /// The start the tags of one PGN game give. The first `FEN` tag is read
    /// with [`GameStart::from_fen`]; a game without one, or with an empty
    /// one, starts from the standard position. `SetUp` is not consulted. Tag
    /// names are compared without case.
    ///
    /// # Errors
    ///
    /// [`GameStartError::Variant`] when the `Variant` tag names anything but
    /// standard chess, whose rules are the only ones the moves are read with;
    /// [`GameStartError::Fen`] when the `FEN` tag cannot be read.
    pub fn of_game(game: &[u8]) -> Result<GameStart, GameStartError> {
        let parts = split_game(game);
        if let Some(variant) = &parts.variant {
            let variant = variant.trim();
            if !variant.is_empty() && !variant.eq_ignore_ascii_case("standard") {
                return Err(GameStartError::Variant {
                    name: variant.to_string(),
                });
            }
        }
        match &parts.start_fen {
            Some(fen) if !fen.trim().is_empty() => GameStart::from_fen(fen),
            _ => Ok(GameStart::Standard),
        }
    }

    /// The position the game starts from.
    #[must_use]
    pub fn position(self) -> Position {
        match self {
            GameStart::Standard => Position::starting(),
            GameStart::Fen(position) => position,
        }
    }

    /// Whether the game starts from the standard position, however that was
    /// said: the first four FEN fields decide, the counters do not.
    #[must_use]
    pub fn is_standard(self) -> bool {
        match self {
            GameStart::Standard => true,
            GameStart::Fen(position) => four_fields(&position) == STANDARD_START,
        }
    }
}

/// The first four FEN fields of `position`, its en passant square given only
/// when a capture there is legal.
fn four_fields(position: &Position) -> String {
    position.epd_with_legal_en_passant().to_string()
}

/// Why a game has no start to read its moves from.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum GameStartError {
    /// A `Variant` tag naming anything but standard chess.
    Variant {
        /// The variant as written.
        name: String,
    },
    /// A FEN that is not one, or whose position is not legal.
    Fen {
        /// The FEN as written.
        fen: String,
        /// What is wrong with it; the error's [`source`](core::error::Error::source).
        error: FenError,
    },
}

impl fmt::Display for GameStartError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GameStartError::Variant { name } => write!(formatter, "variant {name}: only standard chess is read"),
            GameStartError::Fen { fen, error } => write!(formatter, "start position {fen}: {error}"),
        }
    }
}

impl core::error::Error for GameStartError {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            GameStartError::Variant { .. } => None,
            GameStartError::Fen { error, .. } => Some(error),
        }
    }
}

/// Why a game has no main line. `ply` is the 1-based half-move, counted from
/// the start of the game, at which the main line stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum MainLineError {
    /// No move at all (a forfeit, an unplayed game).
    NoMoves,
    /// A token that is neither a move, a move number, a result nor an
    /// annotation, or an unterminated comment or variation.
    Unreadable {
        /// Half-move at which the main line stopped, from 1.
        ply: u32,
        /// The token as written.
        token: String,
    },
    /// A move that no legal move matches.
    Illegal {
        /// Half-move at which the main line stopped, from 1.
        ply: u32,
        /// The move as written.
        san: String,
    },
    /// A move that several legal moves match.
    Ambiguous {
        /// Half-move at which the main line stopped, from 1.
        ply: u32,
        /// The move as written.
        san: String,
    },
    /// A null move (`--`, `Z0`).
    NullMove {
        /// Half-move at which the main line stopped, from 1.
        ply: u32,
    },
}

impl fmt::Display for MainLineError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MainLineError::NoMoves => formatter.write_str("no moves"),
            MainLineError::Unreadable { ply, token } => write!(formatter, "unreadable token at ply {ply}: {token}"),
            MainLineError::Illegal { ply, san } => write!(formatter, "illegal move at ply {ply}: {san}"),
            MainLineError::Ambiguous { ply, san } => write!(formatter, "ambiguous move at ply {ply}: {san}"),
            MainLineError::NullMove { ply } => write!(formatter, "null move at ply {ply}"),
        }
    }
}

impl core::error::Error for MainLineError {}

impl MainLineError {
    /// The ply at which the main line stopped, when the error has one.
    #[must_use]
    pub fn ply(&self) -> Option<u32> {
        match self {
            MainLineError::Unreadable { ply, .. }
            | MainLineError::Illegal { ply, .. }
            | MainLineError::Ambiguous { ply, .. }
            | MainLineError::NullMove { ply } => Some(*ply),
            MainLineError::NoMoves => None,
        }
    }
}

/// The main line of one PGN game played from `start`, as text: the moves in
/// UCI notation separated by single spaces, after the first four FEN fields of
/// `start` and a space when it is not the standard position.
///
/// `game` is a movetext, or a whole game: tag pairs before the movetext are
/// passed over, and say nothing of the start.
///
/// ```
/// use edwards::{GameStart, main_line};
///
/// let game = b"1. e4 {best by test} e5 (1... c5) 2. Nf3 1-0";
/// assert_eq!(main_line(GameStart::Standard, game).unwrap(), "e2e4 e7e5 g1f3");
///
/// let start = GameStart::from_fen("4k3/8/8/8/8/8/8/4K3 w - - 0 1").unwrap();
/// assert_eq!(main_line(start, b"1. Ke2 *").unwrap(), "4k3/8/8/8/8/8/8/4K3 w - - e1e2");
/// ```
///
/// # Errors
///
/// The reason the main line cannot be read: see [`MainLineError`].
pub fn main_line(start: GameStart, game: &[u8]) -> Result<String, MainLineError> {
    let movetext = split_game(game).movetext;
    let mut position = start.position();
    let mut text = String::with_capacity(movetext.len() / 2);
    if !start.is_standard() {
        text.push_str(&four_fields(&position));
    }
    let mut played: u32 = 0;
    for token in Tokens::new(movetext) {
        let ply = played + 1;
        let token = match token {
            Token::Move(token) => token,
            Token::End => break,
            Token::Unreadable(token) => {
                return Err(MainLineError::Unreadable {
                    ply,
                    token: String::from_utf8_lossy(token).into_owned(),
                });
            }
        };
        let chess_move = resolve(&position, token, ply)?;
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(&Uci::from_move(chess_move).to_string());
        position = position.play_unchecked(chess_move);
        played = ply;
    }
    if played == 0 {
        return Err(MainLineError::NoMoves);
    }
    Ok(text)
}

/// The SHA-256 of `prefix` followed by the [`main_line`] of `game` played from
/// `start`.
///
/// The prefix belongs to the caller: it names what the hash is for and its
/// version, so that two uses of a main line never share a value. A caller that
/// stores the hash keeps its prefix for ever, and keeps as many of the 32
/// bytes as it needs.
///
/// ```
/// use edwards::{GameStart, main_line_hash};
///
/// // printf '%s' 'example-v1:e2e4 e7e5' | sha256sum
/// let hash = main_line_hash(b"example-v1:", GameStart::Standard, b"1. e4 e5 *").unwrap();
/// assert_eq!(hash[..4], [0xa1, 0x15, 0x33, 0xd8]);
/// ```
///
/// # Errors
///
/// The reason the main line cannot be read: see [`MainLineError`].
pub fn main_line_hash(prefix: &[u8], start: GameStart, game: &[u8]) -> Result<[u8; 32], MainLineError> {
    let text = main_line(start, game)?;
    let mut hasher = Sha256::new();
    hasher.update(prefix);
    hasher.update(text.as_bytes());
    let mut hash = [0u8; 32];
    hash.copy_from_slice(&hasher.finalize());
    Ok(hash)
}

/// The parts of a PGN game this module reads.
struct GameParts<'a> {
    variant: Option<String>,
    start_fen: Option<String>,
    movetext: &'a [u8],
}

/// Reads the tag pairs at the start of a game, keeping `Variant` and `FEN`;
/// the movetext is everything after the last tag pair. A blank line
/// between tags and moves is not required.
fn split_game(bytes: &[u8]) -> GameParts<'_> {
    let mut parts = GameParts {
        variant: None,
        start_fen: None,
        movetext: &[],
    };
    let mut position = if bytes.starts_with(b"\xef\xbb\xbf") { 3 } else { 0 };
    loop {
        while position < bytes.len() && bytes[position].is_ascii_whitespace() {
            position += 1;
        }
        if position >= bytes.len() || bytes[position] != b'[' {
            break;
        }
        let Some((name, value, end)) = read_tag(bytes, position) else {
            break;
        };
        if name.eq_ignore_ascii_case(b"Variant") && parts.variant.is_none() {
            parts.variant = Some(value);
        } else if name.eq_ignore_ascii_case(b"FEN") && parts.start_fen.is_none() {
            parts.start_fen = Some(value);
        }
        position = end;
    }
    parts.movetext = &bytes[position.min(bytes.len())..];
    parts
}

/// Reads one `[Name "value"]` tag pair starting at `start` (on the `[`).
/// Returns the name, the unescaped value and the position after the `]`.
fn read_tag(bytes: &[u8], start: usize) -> Option<(&[u8], String, usize)> {
    let mut position = start + 1;
    let name_start = position;
    while position < bytes.len() && !bytes[position].is_ascii_whitespace() && bytes[position] != b'"' {
        position += 1;
    }
    let name = &bytes[name_start..position];
    while position < bytes.len() && bytes[position] != b'"' {
        if bytes[position] == b']' || bytes[position] == b'\n' {
            return None;
        }
        position += 1;
    }
    position += 1;
    let mut value = Vec::new();
    while position < bytes.len() && bytes[position] != b'"' {
        if bytes[position] == b'\\' && position + 1 < bytes.len() {
            position += 1;
        }
        value.push(bytes[position]);
        position += 1;
    }
    while position < bytes.len() && bytes[position] != b']' {
        if bytes[position] == b'\n' {
            return None;
        }
        position += 1;
    }
    if position >= bytes.len() {
        return None;
    }
    Some((name, String::from_utf8_lossy(&value).into_owned(), position + 1))
}

/// One significant token of the main line.
enum Token<'a> {
    /// A token that should be a move.
    Move(&'a [u8]),
    /// A result token: the game ends here.
    End,
    /// Something that is not part of PGN movetext.
    Unreadable(&'a [u8]),
}

/// Iterator over the main line's tokens: comments, variations, NAGs,
/// annotation marks, move numbers and `e.p.` are skipped; everything else
/// is reported.
struct Tokens<'a> {
    bytes: &'a [u8],
    position: usize,
    finished: bool,
}

impl<'a> Tokens<'a> {
    fn new(bytes: &'a [u8]) -> Tokens<'a> {
        Tokens {
            bytes,
            position: 0,
            finished: false,
        }
    }

    fn at_line_start(&self) -> bool {
        self.position == 0 || matches!(self.bytes[self.position - 1], b'\n' | b'\r')
    }

    /// Moves past the next `byte`; false if there is none.
    fn skip_past(&mut self, byte: u8) -> bool {
        if let Some(offset) = self.bytes[self.position..]
            .iter()
            .position(|&candidate| candidate == byte)
        {
            self.position += offset + 1;
            true
        } else {
            self.position = self.bytes.len();
            false
        }
    }

    /// Moves past the end of the line, a bare `\r` counting as one.
    fn skip_line(&mut self) {
        match self.bytes[self.position..]
            .iter()
            .position(|&candidate| candidate == b'\n' || candidate == b'\r')
        {
            Some(offset) => self.position += offset + 1,
            None => self.position = self.bytes.len(),
        }
    }

    /// Skips a variation, the opening parenthesis already consumed.
    fn skip_variation(&mut self) -> bool {
        let mut depth = 1usize;
        while self.position < self.bytes.len() {
            if self.bytes[self.position] == b'%' && self.at_line_start() {
                self.skip_line();
                continue;
            }
            let byte = self.bytes[self.position];
            self.position += 1;
            match byte {
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        return true;
                    }
                }
                b'{' => {
                    if !self.skip_past(b'}') {
                        return false;
                    }
                }
                b';' => self.skip_line(),
                _ => {}
            }
        }
        false
    }
}

fn is_token_end(byte: u8) -> bool {
    byte.is_ascii_whitespace() || matches!(byte, b'{' | b'}' | b'(' | b')' | b';' | b'$')
}

impl<'a> Iterator for Tokens<'a> {
    type Item = Token<'a>;

    fn next(&mut self) -> Option<Token<'a>> {
        if self.finished {
            return None;
        }
        loop {
            if self.position >= self.bytes.len() {
                return None;
            }
            let byte = self.bytes[self.position];
            if byte.is_ascii_whitespace() {
                self.position += 1;
                continue;
            }
            if byte == b'%' && self.at_line_start() {
                self.skip_line();
                continue;
            }
            match byte {
                b'{' => {
                    let start = self.position;
                    self.position += 1;
                    if !self.skip_past(b'}') {
                        self.finished = true;
                        return Some(Token::Unreadable(&self.bytes[start..=start]));
                    }
                    continue;
                }
                b';' => {
                    self.skip_line();
                    continue;
                }
                b'(' => {
                    let start = self.position;
                    self.position += 1;
                    if !self.skip_variation() {
                        self.finished = true;
                        return Some(Token::Unreadable(&self.bytes[start..=start]));
                    }
                    continue;
                }
                b'}' | b')' => {
                    self.finished = true;
                    return Some(Token::Unreadable(&self.bytes[self.position..=self.position]));
                }
                b'$' => {
                    let start = self.position;
                    self.position += 1;
                    let digits_start = self.position;
                    while self.position < self.bytes.len() && self.bytes[self.position].is_ascii_digit() {
                        self.position += 1;
                    }
                    if self.position == digits_start {
                        self.finished = true;
                        return Some(Token::Unreadable(&self.bytes[start..self.position]));
                    }
                    continue;
                }
                _ => {}
            }
            let start = self.position;
            while self.position < self.bytes.len() && !is_token_end(self.bytes[self.position]) {
                self.position += 1;
            }
            let token = &self.bytes[start..self.position];
            match classify(token) {
                Classified::Skip => {}
                Classified::End => {
                    self.finished = true;
                    return Some(Token::End);
                }
                Classified::Move(text) => return Some(Token::Move(text)),
            }
        }
    }
}

enum Classified<'a> {
    Skip,
    End,
    Move(&'a [u8]),
}

/// Sorts a raw token into result, move number, annotation or move. A move
/// number glued to its move (`12.e4`, `12...Nf3`) yields the move.
fn classify(token: &[u8]) -> Classified<'_> {
    if matches!(token, b"1-0" | b"0-1" | b"1/2-1/2" | b"*") || token == "½-½".as_bytes() {
        return Classified::End;
    }
    if token == b"e.p."
        || (!token.is_empty() && move_number_dots(token) == token.len())
        || token.iter().all(|byte| matches!(byte, b'!' | b'?' | b'+' | b'#'))
        || is_evaluation_sign(token)
    {
        return Classified::Skip;
    }
    let digits = token.iter().take_while(|byte| byte.is_ascii_digit()).count();
    if digits > 0 {
        let rest = &token[digits..];
        let dots = move_number_dots(rest);
        if rest.is_empty() || dots > 0 {
            let rest = &rest[dots..];
            return if rest.is_empty() {
                Classified::Skip
            } else {
                classify(rest)
            };
        }
    }
    Classified::Move(token)
}

/// Evaluation signs written as text after a move (`+/-`, `=`, `∞`, …), as
/// some sources do instead of NAGs. En dashes and minus signs count as
/// hyphens. `--` is not one: it is a null move.
fn is_evaluation_sign(token: &[u8]) -> bool {
    const SIGNS: [&str; 20] = [
        "+-", "-+", "+--", "--+", "+/-", "-/+", "+/=", "=/+", "+=", "=+", "=", "∞", "=/∞", "∞/=", "±", "∓", "⩲", "⩱",
        "+-+", "-+-",
    ];
    let text = String::from_utf8_lossy(token).replace(['–', '−'], "-");
    SIGNS.contains(&text.as_str())
}

/// Length of the leading run of `.` and `…` after a move number.
fn move_number_dots(bytes: &[u8]) -> usize {
    let ellipsis = "…".as_bytes();
    let mut length = 0;
    loop {
        if bytes[length..].starts_with(b".") {
            length += 1;
        } else if bytes[length..].starts_with(ellipsis) {
            length += ellipsis.len();
        } else {
            return length;
        }
    }
}

/// The token without the annotation marks, check signs and `e.p.` after its
/// move.
fn without_marks(token: &[u8]) -> &[u8] {
    let mut text = token;
    loop {
        text = match text {
            [before @ .., b'!' | b'?' | b'+' | b'#'] => before,
            _ => match text.strip_suffix(b"e.p.") {
                Some(before) => before,
                None => return text,
            },
        };
    }
}

/// The legal move a token designates. The move as written first; when no legal
/// move matches, the same move with the capture sign ignored (a missing or
/// superfluous `x`), accepted only if exactly one legal move matches. A pawn
/// capture names the file it comes from: `d5` is never read as `exd5`.
fn resolve(position: &Position, token: &[u8], ply: u32) -> Result<Move, MainLineError> {
    let text = || String::from_utf8_lossy(token).into_owned();
    let written = match read_word(without_marks(token)) {
        Some(Word::Move(written)) => written,
        Some(Word::NullMove) => return Err(MainLineError::NullMove { ply }),
        None => return Err(MainLineError::Unreadable { ply, token: text() }),
    };
    let found = match written.to_move(position) {
        Err(SanError::Illegal) => written.to_move_ignoring_capture(position),
        found => found,
    };
    found.map_err(|error| match error {
        SanError::Ambiguous => MainLineError::Ambiguous { ply, san: text() },
        _ => MainLineError::Illegal { ply, san: text() },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moves(movetext: &str) -> Result<String, MainLineError> {
        main_line(GameStart::Standard, movetext.as_bytes())
    }

    /// The main line of a game from the start its tags give.
    fn main_line_of(game: &[u8]) -> String {
        main_line(GameStart::of_game(game).unwrap(), game).unwrap()
    }

    #[test]
    fn move_numbers_glued_or_restated_are_skipped() {
        assert_eq!(moves("1.e4 1...e5 2.Nf3 2…Nc6").unwrap(), "e2e4 e7e5 g1f3 b8c6");
    }

    #[test]
    fn annotations_and_nags_are_skipped() {
        assert_eq!(moves("1. e4! $1 e5?! 2. Nf3 !! Nc6 +").unwrap(), "e2e4 e7e5 g1f3 b8c6");
    }

    #[test]
    fn evaluation_signs_written_as_text_are_skipped() {
        assert_eq!(
            moves("1. e4 +/- e5 = 2. Nf3 +/– Nc6 ∞ 3. Bb5 −/+ *").unwrap(),
            "e2e4 e7e5 g1f3 b8c6 f1b5"
        );
        assert_eq!(moves("1. e4 -- 2. d4").unwrap_err(), MainLineError::NullMove { ply: 2 });
    }

    #[test]
    fn text_after_the_result_is_ignored() {
        assert_eq!(moves("1. e4 1-0 garbage").unwrap(), "e2e4");
    }

    #[test]
    fn an_unterminated_comment_is_unreadable() {
        assert_eq!(
            moves("1. e4 { never closed e5").unwrap_err(),
            MainLineError::Unreadable {
                ply: 2,
                token: "{".to_string()
            }
        );
    }

    #[test]
    fn an_unterminated_variation_is_unreadable() {
        assert_eq!(
            moves("1. e4 (1. d4 e5").unwrap_err(),
            MainLineError::Unreadable {
                ply: 2,
                token: "(".to_string()
            }
        );
    }

    #[test]
    fn a_stray_closing_parenthesis_is_unreadable() {
        assert_eq!(
            moves("1. e4 ) e5").unwrap_err(),
            MainLineError::Unreadable {
                ply: 2,
                token: ")".to_string()
            }
        );
    }

    #[test]
    fn tags_without_a_blank_line_before_the_moves() {
        let game = b"[Event \"A\"]\n[White \"W\"]\n1. e4 *\n";
        assert_eq!(main_line_of(game), "e2e4");
    }

    #[test]
    fn escaped_quotes_in_tag_values() {
        let game = b"[Event \"The \\\"Open\\\"\"]\n[Variant \"Standard\"]\n\n1. e4 *\n";
        assert_eq!(main_line_of(game), "e2e4");
    }

    #[test]
    fn a_standard_fen_is_the_standard_start_and_another_is_written_before_the_moves() {
        let standard = b"[SetUp \"1\"]\n[FEN \"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1\"]\n\n1. e4 *";
        assert!(matches!(GameStart::of_game(standard), Ok(GameStart::Standard)));
        assert_eq!(main_line_of(standard), "e2e4");
        let other = b"[SetUp \"1\"]\n[FEN \"4k3/8/8/8/8/8/8/4K3 w - - 0 1\"]\n\n1. Ke2 *";
        assert!(matches!(GameStart::of_game(other), Ok(GameStart::Fen(_))));
        assert_eq!(main_line_of(other), "4k3/8/8/8/8/8/8/4K3 w - - e1e2");
    }

    #[test]
    fn a_variant_has_no_start() {
        let chess960 = b"[Variant \"Chess960\"]\n\n1. e4 *";
        assert_eq!(
            GameStart::of_game(chess960).unwrap_err(),
            GameStartError::Variant {
                name: "Chess960".to_string()
            }
        );
    }

    #[test]
    fn a_fen_that_cannot_be_read_has_no_start() {
        let error = GameStart::from_fen("not a position").unwrap_err();
        assert!(
            matches!(&error, GameStartError::Fen { fen, .. } if fen == "not a position"),
            "{error}"
        );
    }

    #[test]
    fn an_error_reports_its_ply() {
        assert_eq!(moves("1. e4 e5 2. Ke3").unwrap_err().ply(), Some(3));
        assert_eq!(moves("*").unwrap_err().ply(), None);
    }

    #[test]
    fn the_ply_of_an_error_is_counted_from_the_start_of_the_game() {
        let start = GameStart::from_fen("4k3/8/8/8/8/8/8/4K3 b - - 10 40").unwrap();
        assert_eq!(
            main_line(start, b"40... Kd7 41. Ke5").unwrap_err(),
            MainLineError::Illegal {
                ply: 2,
                san: "Ke5".to_string()
            }
        );
    }
}
