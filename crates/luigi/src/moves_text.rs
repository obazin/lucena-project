//! The movetext of a game's slice.

use edwards::{Control, Reader, Visitor};

/// The movetext of `game`, a slice of [`PerGameSlices`](crate::slicer::PerGameSlices): the bytes after its last tag, as they are, but for the blanks before them. A blank line between the tags and the moves is not required, and one inside a comment ends nothing. Empty when nothing follows the tags; the whole slice when it has no tag.
///
/// ```
/// use luigi::moves_text::movetext_bytes;
///
/// let game = b"[Event \"A\"]\n[White \"W\"]\n\n1. e4 e5 *\n";
/// assert_eq!(movetext_bytes(game), b"1. e4 e5 *\n");
/// ```
#[must_use]
pub fn movetext_bytes(game: &[u8]) -> &[u8] {
    let mut reader = Reader::new(game);
    reader.read_game(&mut SkippingMovetext);
    game.get(reader.movetext_offset()..)
        .unwrap_or_default()
        .trim_ascii_start()
}

/// Reads the tags of a game, for the reader to find where they end.
struct SkippingMovetext;

impl Visitor<'_> for SkippingMovetext {
    type Output = ();

    fn begin_movetext(&mut self) -> Control {
        Control::Skip
    }

    fn end_game(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::movetext_bytes;

    #[test]
    fn the_movetext_follows_a_blank_line_of_any_ending() {
        assert_eq!(
            movetext_bytes(b"[Event \"A\"]\n[White \"W\"]\n\n1. e4 *\n"),
            b"1. e4 *\n"
        );
        assert_eq!(movetext_bytes(b"[Event \"A\"]\r\n\r\n1. e4 *\r\n"), b"1. e4 *\r\n");
        assert_eq!(movetext_bytes(b"[Event \"A\"]\r\r1. e4 *\r"), b"1. e4 *\r");
        assert_eq!(
            movetext_bytes(b"[Event \"A\"]\n\n1. e4\r\n\r\ne5\n"),
            b"1. e4\r\n\r\ne5\n"
        );
    }

    #[test]
    fn the_movetext_needs_no_blank_line() {
        assert_eq!(movetext_bytes(b"[Event \"A\"]\n1. e4 *\n"), b"1. e4 *\n");
        assert_eq!(movetext_bytes(b"[Event \"A\"] 1. e4 *\n"), b"1. e4 *\n");
    }

    #[test]
    fn a_blank_line_in_a_comment_ends_nothing() {
        assert_eq!(
            movetext_bytes(b"[Event \"A\"]\n{first\n\nsecond} 1. e4 *\n"),
            b"{first\n\nsecond} 1. e4 *\n"
        );
    }

    #[test]
    fn a_game_without_moves_or_tags() {
        assert_eq!(movetext_bytes(b"[Event \"A\"]\n[White \"W\"]\n"), b"");
        assert_eq!(movetext_bytes(b""), b"");
        assert_eq!(movetext_bytes(b"1. e4 *\n"), b"1. e4 *\n");
    }

    #[test]
    fn comments_and_variations_are_kept_as_they_are() {
        assert_eq!(
            movetext_bytes(b"[Event \"A\"]\n\n1. e4 {best by test} e5 (1... c5) 2. Nf3 *\n"),
            b"1. e4 {best by test} e5 (1... c5) 2. Nf3 *\n"
        );
    }
}
