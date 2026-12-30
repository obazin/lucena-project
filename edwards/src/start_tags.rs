//! What the tags of a game say of its start: the one rule the [`Replay`](crate::Replay) and the main line of a game both follow, so that they never start the same game from two positions.

use std::borrow::Cow;

/// The names a `Variant` tag gives standard chess, compared without case. The PGN standard defines no such tag; exporting programs write these.
const STANDARD_CHESS: [&str; 4] = ["Standard", "Chess", "Normal", "From Position"];

/// The `FEN` and `Variant` tags of a game, read one after the other in its order.
///
/// Their names are compared without case, a blank value says nothing, and the blanks around a value are no part of it. The first `FEN` tag gives the start; one `Variant` tag naming another game than standard chess refuses the game, whatever the others say.
#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct StartTags<'input> {
    fen: Option<&'input [u8]>,
    refused_variant: Option<&'input [u8]>,
}

impl<'input> StartTags<'input> {
    /// The tags of a game that has none yet.
    pub(crate) const fn new() -> Self {
        StartTags {
            fen: None,
            refused_variant: None,
        }
    }

    /// Reads a tag pair, its value raw.
    pub(crate) fn read(&mut self, name: &[u8], value: &'input [u8]) {
        if self.fen.is_none() && name.eq_ignore_ascii_case(b"FEN") && !is_blank(value) {
            self.fen = Some(value);
        } else if self.refused_variant.is_none() && name.eq_ignore_ascii_case(b"Variant") && !is_standard_chess(value) {
            self.refused_variant = Some(value);
        }
    }

    /// The bytes of the `FEN` tag, its escapes read; `None` when the game starts from the standard position.
    pub(crate) fn fen(&self) -> Option<Cow<'input, [u8]>> {
        self.fen.map(unescaped)
    }

    /// The bytes of the first `Variant` tag naming another game than standard chess, its escapes read.
    pub(crate) fn refused_variant(&self) -> Option<Cow<'input, [u8]>> {
        self.refused_variant.map(unescaped)
    }
}

/// Whether a raw `value` says nothing.
fn is_blank(value: &[u8]) -> bool {
    String::from_utf8_lossy(&unescaped(value)).trim().is_empty()
}

/// Whether the raw value of a `Variant` tag names standard chess: a blank one, or one of [`STANDARD_CHESS`].
fn is_standard_chess(value: &[u8]) -> bool {
    let value = unescaped(value);
    let variant = String::from_utf8_lossy(&value);
    let variant = variant.trim();
    variant.is_empty() || STANDARD_CHESS.iter().any(|name| variant.eq_ignore_ascii_case(name))
}

/// The bytes of a tag's raw `value`, each byte after a backslash taken as it is.
fn unescaped(value: &[u8]) -> Cow<'_, [u8]> {
    if !value.contains(&b'\\') {
        return Cow::Borrowed(value);
    }
    let mut text = Vec::with_capacity(value.len());
    let mut bytes = value.iter();
    while let Some(&byte) = bytes.next() {
        text.push(if byte == b'\\' {
            bytes.next().copied().unwrap_or(byte)
        } else {
            byte
        });
    }
    Cow::Owned(text)
}

#[cfg(test)]
mod tests {
    use super::{is_blank, is_standard_chess, unescaped};

    /// The names of standard chess in any case, blanks around them left out, and a blank value, are standard chess; every other name is another game.
    #[test]
    fn only_the_names_of_standard_chess_are_standard() {
        for name in [
            "",
            " ",
            "Standard",
            "STANDARD",
            "chess",
            "Normal",
            "from position",
            " Standard ",
        ] {
            assert!(is_standard_chess(name.as_bytes()), "{name:?}");
        }
        for name in [
            "Chess960",
            "Crazyhouse",
            "Fischerandom",
            "Atomic",
            "From",
            "From  Position",
            "Standard chess",
            "?",
        ] {
            assert!(!is_standard_chess(name.as_bytes()), "{name:?}");
        }
        assert!(!is_standard_chess(&[0xFF]));
    }

    #[test]
    fn a_backslash_gives_the_byte_after_it() {
        assert_eq!(*unescaped(br#"a \"b\" \\ c\"#), *br#"a "b" \ c\"#);
        assert_eq!(*unescaped(b"plain"), *b"plain");
    }

    #[test]
    fn blanks_alone_are_blank() {
        assert!(is_blank(b"") && is_blank(b" \t") && is_blank(b"\\ "));
        assert!(!is_blank(b"?") && !is_blank(&[0xFF]));
    }
}
