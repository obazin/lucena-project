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
