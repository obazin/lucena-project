//! The faults a reader finds in its input.

use core::error::Error;
use core::fmt::{self, Display, Formatter};

/// A fault in the input, found at a byte offset: reported to [`Visitor::error`](crate::Visitor::error), never by a panic.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct PgnError {
    offset: usize,
    kind: PgnErrorKind,
}

/// What the fault is.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[non_exhaustive]
pub enum PgnErrorKind {
    /// A tag pair with no name, no quoted value or no closing bracket, found at its `[` (PGN standard, section 8.1). Reading resumes after its `]`, the first outside quotes, or at its line's end. Also stray text after a tag on its line when a tag pair opens the next line, found at the text and skipped to the line's end.
    MalformedTag,
    /// A tag value with no closing quote followed by `]` before another quote, the end of the input, a blank line or a line starting with `[`, found at its opening quote; reading resumes at the end of its first line.
    UnterminatedTagValue,
    /// A brace comment with no `}` before the end of the input or a line opening a tag pair, found at its `{` (PGN standard, section 5); reading resumes at that line, so the games after it are read, and such a line ends the comment even when its `}` comes later.
    UnterminatedComment,
    /// A `)` with no variation open, found at it (PGN standard, section 8.2.5).
    UnmatchedClosingParenthesis,
    /// A game ending with a variation open, found at the outermost `(` left open.
    UnclosedVariation,
    /// A result inside a variation, found at it: it ends neither the variation nor the game (PGN standard, section 8.2.6).
    ResultInVariation,
    /// A NAG above 255, or a `$` with no digit after it, found at its `$` (PGN standard, section 8.2.4).
    InvalidNag,
}

impl PgnError {
    pub(crate) const fn new(offset: usize, kind: PgnErrorKind) -> PgnError {
        PgnError { offset, kind }
    }

    /// The offset in the input of the byte where the fault starts.
    #[must_use]
    pub const fn offset(self) -> usize {
        self.offset
    }

    /// What the fault is.
    #[must_use]
    pub const fn kind(self) -> PgnErrorKind {
        self.kind
    }
}

impl Display for PgnErrorKind {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            PgnErrorKind::MalformedTag => "malformed tag",
            PgnErrorKind::UnterminatedTagValue => "unterminated tag value",
            PgnErrorKind::UnterminatedComment => "unterminated comment",
            PgnErrorKind::UnmatchedClosingParenthesis => "closing parenthesis with no variation open",
            PgnErrorKind::UnclosedVariation => "variation left open at the end of the game",
            PgnErrorKind::ResultInVariation => "result inside a variation",
            PgnErrorKind::InvalidNag => "NAG above 255 or without digits",
        })
    }
}

impl Display for PgnError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} at byte {}", self.kind, self.offset)
    }
}

impl Error for PgnError {}

#[cfg(test)]
mod tests {
    use super::{PgnError, PgnErrorKind};

    #[test]
    fn an_error_names_its_kind_and_offset() {
        let error = PgnError::new(12, PgnErrorKind::MalformedTag);
        assert_eq!((error.offset(), error.kind()), (12, PgnErrorKind::MalformedTag));
        assert_eq!(error.to_string(), "malformed tag at byte 12");
        assert_eq!(
            PgnError::new(7, PgnErrorKind::UnterminatedTagValue).to_string(),
            "unterminated tag value at byte 7"
        );
    }
}
