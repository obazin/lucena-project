//! Helpers operating on the movetext portion of a per-game PGN byte
//! slice.

use bstr::ByteSlice;

/// Return the bytes after the blank line separating the `[Tag "value"]`
/// block from the moves.
///
/// Recognises both LF (`\n\n`) and CRLF (`\r\n\r\n`) separators;
/// whichever appears first wins (handles mixed-ending files). Returns
/// an empty slice if no separator is found (headers-only games and
/// non-PGN slices alike).
///
/// The returned slice borrows from `game_bytes`.
///
/// # Example
///
/// ```
/// use luigi::moves_text::movetext_bytes;
///
/// let game = b"[Event \"A\"]\n[White \"W\"]\n\n1. e4 e5 *\n";
/// assert_eq!(movetext_bytes(game), b"1. e4 e5 *\n");
/// ```
#[must_use]
pub fn movetext_bytes(game_bytes: &[u8]) -> &[u8] {
    let lf = game_bytes.find(b"\n\n");
    let crlf = game_bytes.find(b"\r\n\r\n");
    match (lf, crlf) {
        (Some(a), Some(b)) if a <= b => &game_bytes[a + 2..],
        (_, Some(b)) => &game_bytes[b + 4..],
        (Some(a), None) => &game_bytes[a + 2..],
        (None, None) => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lf_separator_yields_movetext() {
        let game = b"[Event \"A\"]\n[White \"W\"]\n\n1. e4 e5 *\n";
        assert_eq!(movetext_bytes(game), b"1. e4 e5 *\n");
    }

    #[test]
    fn crlf_separator_yields_movetext() {
        let game = b"[Event \"A\"]\r\n[White \"W\"]\r\n\r\n1. e4 e5 *\r\n";
        assert_eq!(movetext_bytes(game), b"1. e4 e5 *\r\n");
    }

    #[test]
    fn no_blank_line_yields_empty_slice() {
        let game = b"[Event \"A\"]\n[White \"W\"]\n";
        assert_eq!(movetext_bytes(game), b"");
    }

    #[test]
    fn empty_input_yields_empty_slice() {
        assert_eq!(movetext_bytes(b""), b"");
    }

    #[test]
    fn movetext_with_comments_and_variations_is_returned_verbatim() {
        // Comments and variations are inside the movetext portion; the
        // helper doesn't parse them.
        let game = b"[Event \"A\"]\n\n1. e4 {best by test} e5 (1... c5) 2. Nf3 *\n";
        assert_eq!(movetext_bytes(game), b"1. e4 {best by test} e5 (1... c5) 2. Nf3 *\n");
    }

    #[test]
    fn earliest_separator_wins_on_mixed_endings() {
        // LF blank line appears before a stray CRLF inside the
        // movetext content — the first separator is the structural one.
        let game = b"[Event \"A\"]\n\nmovetext_with_crlf\r\n\r\nstuff\n";
        assert_eq!(movetext_bytes(game), b"movetext_with_crlf\r\n\r\nstuff\n");
    }
}
