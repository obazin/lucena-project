//! The position a game starts from, and why a game may have none.

use core::fmt;

use lucena::{FenError, Position};

use super::game_parts::split_game;
use crate::fen_tag::read_fen_tag;

/// First four FEN fields of the standard starting position.
const STANDARD_START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq -";

/// The position a game starts from.
///
/// It is an argument of [`main_line`](crate::main_line()) and [`main_line_hash`](crate::main_line_hash), never read from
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

    /// The start the tags of one PGN game give. The first `FEN` tag that is
    /// not blank is read with [`GameStart::from_fen`]; a game without one
    /// starts from the standard position. `SetUp` is not consulted. Tag names
    /// are compared without case. [`Replay`](crate::Replay) follows the same rule.
    ///
    /// # Errors
    ///
    /// [`GameStartError::Variant`] when a `Variant` tag names anything but
    /// standard chess (`Standard`, `Chess`, `Normal` or `From Position`, in any case), whose rules are the only ones the moves are read with;
    /// [`GameStartError::Tag`] when a tag pair cannot be read and may hide the
    /// start, or stands after a comment; [`GameStartError::Fen`] when the `FEN`
    /// tag is no position.
    pub fn of_game(game: &[u8]) -> Result<GameStart, GameStartError> {
        let parts = split_game(game);
        let tags = parts.start;
        if let Some(variant) = tags.refused_variant() {
            return Err(GameStartError::Variant {
                name: String::from_utf8_lossy(&variant).trim().to_string(),
            });
        }
        if let Some(tag) = parts.doubtful_tag {
            return Err(GameStartError::Tag {
                tag: String::from_utf8_lossy(tag).trim().to_string(),
            });
        }
        match tags.fen() {
            Some(fen) => GameStart::from_fen(&String::from_utf8_lossy(&fen)),
            None => Ok(GameStart::Standard),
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
pub(super) fn four_fields(position: &Position) -> String {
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
    /// A tag pair that cannot be read, or may hold more than itself, where it
    /// could hide the start or a move: a `FEN` tag left open, or a tag whose
    /// value takes the one after it.
    Tag {
        /// The first line of the tag, from its `[`.
        tag: String,
    },
}

impl fmt::Display for GameStartError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GameStartError::Variant { name } => write!(formatter, "variant {name}: only standard chess is read"),
            GameStartError::Fen { fen, error } => write!(formatter, "start position {fen}: {error}"),
            GameStartError::Tag { tag } => write!(formatter, "tag {tag}: the start of the game is in doubt"),
        }
    }
}

impl core::error::Error for GameStartError {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            GameStartError::Variant { .. } | GameStartError::Tag { .. } => None,
            GameStartError::Fen { error, .. } => Some(error),
        }
    }
}
