//! Crate-wide error type.

use thiserror::Error;

/// Errors returned by fallible operations in this crate.
#[derive(Debug, Error)]
pub enum Error {
    /// A brace comment is left open: what follows it cannot be told apart
    /// from its text. The inner string is edwards's message, with the
    /// byte offset of the comment.
    ///
    /// Distinct from a move that is not legal: the game's text cannot be
    /// read to its end, whatever its moves.
    #[error("PGN tokeniser error: {0}")]
    Tokeniser(String),
}

/// Shorthand for `std::result::Result<T, Error>`.
pub type Result<T> = std::result::Result<T, Error>;
