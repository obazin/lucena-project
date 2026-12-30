//! Why a game cannot be read.

use edwards::PgnError;

/// Why a game cannot be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// A brace comment is left open: what follows it in the game cannot be told apart from its text. The reader's fault holds the offset of the comment in the bytes given.
    ///
    /// Distinct from a move that is not legal: the game's text cannot be read to its end, whatever its moves.
    #[error("game not read to its end: {0}")]
    OpenComment(#[source] PgnError),
}

/// Shorthand for `std::result::Result<T, Error>`.
pub type Result<T> = std::result::Result<T, Error>;
