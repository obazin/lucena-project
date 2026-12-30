//! Why a game has no main line.

use core::fmt;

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
