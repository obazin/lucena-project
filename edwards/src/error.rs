//! The faults a reader finds in its input.

use core::error::Error;
use core::fmt::{self, Display, Formatter};

use lucena::SanSyntaxError;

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
    /// A tag pair with no name, no quoted value or no closing bracket, found at its `[` (PGN standard, section 8.1). Reading resumes after its `]`, the first outside quotes, at a tag pair opening before it on its line, or at its line's end. Also stray text after a tag on its line when a tag pair opens the next line, text that starts no movetext (a move number, a move, a result, a variation or a NAG, its line ending in a result or the next line repeating a Seven Tag Roster tag), found at the text and skipped up to the next comment or tag pair on its line, or to the line's end.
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
    /// A NAG above 255, or a `$` with no digit after it, found at its `$` (PGN standard, section 8.2.4); or a run of `!` and `?` ending a word that is none of the six annotation glyphs (section 8.2.3.8), found at its first byte, the move before it read.
    InvalidNag,
    /// A word of the movetext that is neither a move number, a result, a check sign standing alone nor a SAN read leniently, one `.` or `,` after it dropped (PGN standard, section 8.2.3; decisions 0008 and 0011), found at its first byte past the move number; the null move `--` is one. lucena's error says why, and is the error's [`source`](Error::source).
    InvalidSan(SanSyntaxError),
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
        match self {
            PgnErrorKind::MalformedTag => formatter.write_str("malformed tag"),
            PgnErrorKind::UnterminatedTagValue => formatter.write_str("unterminated tag value"),
            PgnErrorKind::UnterminatedComment => formatter.write_str("unterminated comment"),
            PgnErrorKind::UnmatchedClosingParenthesis => {
                formatter.write_str("closing parenthesis with no variation open")
            }
            PgnErrorKind::UnclosedVariation => formatter.write_str("variation left open at the end of the game"),
            PgnErrorKind::ResultInVariation => formatter.write_str("result inside a variation"),
            PgnErrorKind::InvalidNag => formatter.write_str("NAG above 255 or without digits"),
            PgnErrorKind::InvalidSan(error) => write!(formatter, "invalid SAN ({error})"),
        }
    }
}

impl Display for PgnError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} at byte {}", self.kind, self.offset)
    }
}

impl Error for PgnError {
    /// lucena's error for a word that is no SAN.
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match &self.kind {
            PgnErrorKind::InvalidSan(error) => Some(error),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use core::error::Error;

    use lucena::SanSyntaxError;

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

    /// A word that is no SAN carries lucena's error, which is its source and part of its text.
    #[test]
    fn an_invalid_san_has_lucenas_error_as_its_source() {
        let error = PgnError::new(3, PgnErrorKind::InvalidSan(SanSyntaxError::NullMove));
        assert_eq!(
            error.to_string(),
            format!("invalid SAN ({}) at byte 3", SanSyntaxError::NullMove)
        );
        assert_eq!(
            error.source().map(ToString::to_string),
            Some(SanSyntaxError::NullMove.to_string())
        );
        assert!(PgnError::new(0, PgnErrorKind::InvalidNag).source().is_none());
    }
}
