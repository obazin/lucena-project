//! The words of a movetext other than results: move numbers (PGN standard, section 8.2.2) and moves (section 8.2.3), split apart in place.

/// The move a movetext word holds and its offset in the word, past the move number before it: digits followed by periods, periods alone, or digits alone, which some games write without periods (section 8.2.2). `None` when the word holds no move: a move number alone, or a byte standing alone that a movetext gives no meaning, a stray `[`, `}` or `]`, or the `<` and `>` reserved by section 7.
pub(crate) fn move_of(word: &[u8]) -> Option<(usize, &[u8])> {
    let digits = word.iter().take_while(|byte| byte.is_ascii_digit()).count();
    let periods = word.iter().skip(digits).take_while(|&&byte| byte == b'.').count();
    let start = if periods > 0 || digits == word.len() {
        digits + periods
    } else {
        0
    };
    match word.get(start..) {
        None | Some([] | [b'[' | b'}' | b']' | b'<' | b'>']) => None,
        Some(token) => Some((start, token)),
    }
}

#[cfg(test)]
mod tests {
    use super::move_of;

    /// Section 8.2.2: a move number with one period for White's move, three for Black's, glued to the move or alone; digits alone and periods alone are move numbers too.
    #[test]
    fn a_move_number_is_split_off() {
        assert_eq!(move_of(b"e4"), Some((0, &b"e4"[..])));
        assert_eq!(move_of(b"1.e4"), Some((2, &b"e4"[..])));
        assert_eq!(move_of(b"12...Nf6"), Some((5, &b"Nf6"[..])));
        assert_eq!(move_of(b"...Nf6"), Some((3, &b"Nf6"[..])));
        assert_eq!(move_of(b"1."), None);
        assert_eq!(move_of(b"12..."), None);
        assert_eq!(move_of(b"12"), None);
        assert_eq!(move_of(b"..."), None);
    }

    /// Castling written with zeros starts with a digit and no period: it is no move number.
    #[test]
    fn castling_with_zeros_is_kept_whole() {
        assert_eq!(move_of(b"0-0"), Some((0, &b"0-0"[..])));
        assert_eq!(move_of(b"0-0-0"), Some((0, &b"0-0-0"[..])));
        assert_eq!(move_of(b"5.0-0"), Some((2, &b"0-0"[..])));
        assert_eq!(move_of(b"12e4"), Some((0, &b"12e4"[..])));
    }

    /// A byte that ends a word, standing alone with no meaning in a movetext, holds no move.
    #[test]
    fn a_stray_byte_holds_no_move() {
        for stray in [b"[", b"}", b"]", b"<", b">"] {
            assert_eq!(move_of(stray), None);
        }
        assert_eq!(move_of(b"-"), Some((0, &b"-"[..])));
    }
}
