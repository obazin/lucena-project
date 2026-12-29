//! The words of a movetext other than results: move numbers (PGN standard, section 8.2.2), moves (section 8.2.3) and the annotation glyphs after them (section 8.2.3.8), split apart in place.

use crate::Nag;

/// What a movetext word other than a result holds: a move, as its offset in the word and its bytes, and the annotation after it, each part possibly missing.
#[derive(PartialEq, Eq, Debug)]
pub(crate) struct Parts<'input> {
    pub(crate) san: Option<(usize, &'input [u8])>,
    pub(crate) glyph: Option<Glyph>,
}

/// The run of `!` and `?` ending a movetext word.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Glyph {
    /// One of the six glyphs of section 8.2.3.8, as its NAG.
    Nag(Nag),
    /// Any other run, at its offset in the word.
    Unknown(usize),
}

/// Whether a movetext word is a move alone, as most are: a letter first, so no move number and no result, and no `!`, `?` or `.` last, so no glyph, no `e.p.` and no full stop. [`parts`] finds the whole word a move in it, with no glyph, so the reader reads it without splitting it; but for a comma ending it, which no SAN holds: the reader splits the word once it is refused, so that the moves with none pay nothing for it.
#[inline]
pub(crate) fn is_move_alone(word: &[u8]) -> bool {
    word.first().is_some_and(u8::is_ascii_alphabetic) && !matches!(word.last(), Some(b'!' | b'?' | b'.'))
}

/// Whether a movetext word is a move number alone, as most words but moves are: digits, then periods to its end. [`parts`] finds no move and no glyph in it, so the reader drops it without splitting it.
#[inline]
pub(crate) fn is_move_number_alone(word: &[u8]) -> bool {
    let digits = word.iter().take_while(|byte| byte.is_ascii_digit()).count();
    digits > 0
        && word
            .get(digits..)
            .is_some_and(|periods| periods.iter().all(|&byte| byte == b'.'))
}

/// Splits a movetext word into its move and its glyph: one punctuation mark ending the word is dropped (decision 0011), the run of `!` and `?` comes before it, then `e.p.`, dropped (decision 0008), and the move number starts the word.
#[inline(never)]
pub(crate) fn parts(word: &[u8]) -> Parts<'_> {
    let word = unpunctuated(word);
    let rest = unannotated(word);
    let glyph = word
        .get(rest.len()..)
        .filter(|run| !run.is_empty())
        .map(|run| glyph_nag(run).map_or(Glyph::Unknown(rest.len()), Glyph::Nag));
    let rest = rest.strip_suffix(b"e.p.").unwrap_or(rest);
    Parts {
        san: move_of(rest),
        glyph,
    }
}

/// The word without the `.` or `,` ending it, a sentence's punctuation after a move; the period of `e.p.`, and a mark alone or after a move number alone, are kept.
fn unpunctuated(word: &[u8]) -> &[u8] {
    match word {
        [before @ .., b'.' | b',']
            if !before.is_empty() && !is_move_number_alone(before) && !word.ends_with(b"e.p.") =>
        {
            before
        }
        _ => word,
    }
}

/// The word without the run of `!` and `?` ending it.
pub(crate) fn unannotated(word: &[u8]) -> &[u8] {
    let run = word
        .iter()
        .rev()
        .take_while(|&&byte| matches!(byte, b'!' | b'?'))
        .count();
    word.get(..word.len() - run).unwrap_or(word)
}

/// The NAG of one of the six annotation glyphs of section 8.2.3.8, numbered by the table of section 10, `!` 1, `?` 2, `!!` 3, `??` 4, `!?` 5 and `?!` 6.
fn glyph_nag(glyph: &[u8]) -> Option<Nag> {
    let value = match glyph {
        b"!" => 1,
        b"?" => 2,
        b"!!" => 3,
        b"??" => 4,
        b"!?" => 5,
        b"?!" => 6,
        _ => return None,
    };
    Some(Nag::new(value))
}

/// The move a movetext word holds and its offset in the word, past the move number before it: digits followed by periods, periods alone, or digits alone, which some games write without periods (section 8.2.2). `None` when the word holds no move: a move number alone, a check sign set apart from its move (decision 0011), or a byte standing alone that a movetext gives no meaning, a stray `[`, `}` or `]`, or the `<` and `>` reserved by section 7.
fn move_of(word: &[u8]) -> Option<(usize, &[u8])> {
    let digits = word.iter().take_while(|byte| byte.is_ascii_digit()).count();
    let periods = word.iter().skip(digits).take_while(|&&byte| byte == b'.').count();
    let start = if periods > 0 || digits == word.len() {
        digits + periods
    } else {
        0
    };
    match word.get(start..) {
        None | Some([] | [b'+' | b'#' | b'[' | b'}' | b']' | b'<' | b'>']) => None,
        Some(token) => Some((start, token)),
    }
}

#[cfg(test)]
mod tests {
    use super::{Glyph, Parts, is_move_alone, is_move_number_alone, move_of, parts, unannotated};
    use crate::{GameResult, Nag};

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

    /// Section 8.2.3.8: each glyph is its NAG, after a check sign; another run of `!` and `?` is unknown, at its offset, the move before it kept.
    #[test]
    fn a_glyph_is_split_off_as_its_nag() {
        for (glyph, value) in [("!", 1), ("?", 2), ("!!", 3), ("??", 4), ("!?", 5), ("?!", 6)] {
            let word = format!("12.Nf3+{glyph}");
            let nag = Some(Glyph::Nag(Nag::new(value)));
            assert_eq!(
                parts(word.as_bytes()),
                Parts {
                    san: Some((3, &b"Nf3+"[..])),
                    glyph: nag
                }
            );
            assert_eq!(parts(glyph.as_bytes()), Parts { san: None, glyph: nag });
        }
        for word in [&b"Nf3!!!"[..], b"Nf3?!?"] {
            assert_eq!(
                parts(word),
                Parts {
                    san: Some((0, &b"Nf3"[..])),
                    glyph: Some(Glyph::Unknown(3))
                }
            );
        }
        assert_eq!(
            parts(b"!!!"),
            Parts {
                san: None,
                glyph: Some(Glyph::Unknown(0))
            }
        );
        assert_eq!(
            parts(b"Nf3!+"),
            Parts {
                san: Some((0, &b"Nf3!+"[..])),
                glyph: None
            }
        );
    }

    /// A result keeps its bytes once the run of `!` and `?` after it is gone.
    #[test]
    fn a_word_is_read_without_its_glyph() {
        assert_eq!(unannotated(b"1-0!"), b"1-0");
        assert_eq!(unannotated(b"*?!"), b"*");
        assert_eq!(unannotated(b"1-0"), b"1-0");
        assert_eq!(unannotated(b"??"), b"");
    }

    /// `e.p.` after an en passant capture is dropped, glued to it or alone, before a glyph too.
    #[test]
    fn e_p_is_dropped() {
        assert_eq!(
            parts(b"exd6e.p."),
            Parts {
                san: Some((0, &b"exd6"[..])),
                glyph: None
            }
        );
        assert_eq!(parts(b"e.p."), Parts { san: None, glyph: None });
        let good = Some(Glyph::Nag(Nag::new(1)));
        assert_eq!(
            parts(b"exd6e.p.!"),
            Parts {
                san: Some((0, &b"exd6"[..])),
                glyph: good
            }
        );
        assert_eq!(parts(b"e.p.!"), Parts { san: None, glyph: good });
    }

    /// One `.` or `,` ending a move is dropped (decision 0011), after its glyph or its `e.p.` too; a second one, or one before the glyph, stays with the move.
    #[test]
    fn one_punctuation_mark_ending_a_move_is_dropped() {
        let good = Some(Glyph::Nag(Nag::new(1)));
        for mark in [".", ","] {
            for (written, offset, san, glyph) in [
                ("Nf3", 0, "Nf3", None),
                ("12.Nf3+", 3, "Nf3+", None),
                ("0-0", 0, "0-0", None),
                ("Nf3!", 0, "Nf3", good),
                ("exd6e.p.", 0, "exd6", None),
                ("Nf3.", 0, "Nf3.", None),
            ] {
                let word = format!("{written}{mark}");
                let san = Some((offset, san.as_bytes()));
                assert_eq!(parts(word.as_bytes()), Parts { san, glyph }, "{word}");
            }
        }
        assert_eq!(
            parts(b"Nf3.!"),
            Parts {
                san: Some((0, &b"Nf3."[..])),
                glyph: good
            }
        );
    }

    /// A comma alone, or after a move number, ends no move: it is kept, for the SAN reader to refuse.
    #[test]
    fn a_comma_after_no_move_is_kept() {
        assert_eq!(move_of(b","), Some((0, &b","[..])));
        for (word, offset) in [(&b","[..], 0), (b"12,", 0), (b"12.,", 3)] {
            let san = word.get(offset..).map(|token| (offset, token));
            assert_eq!(parts(word), Parts { san, glyph: None });
        }
    }

    /// A check sign standing alone holds no move, its glyph and its punctuation split off as a move's (decision 0011); two signs are no check sign.
    #[test]
    fn a_check_sign_alone_holds_no_move() {
        let good = Some(Glyph::Nag(Nag::new(1)));
        for (word, glyph) in [
            (&b"+"[..], None),
            (b"#", None),
            (b"+.", None),
            (b"#,", None),
            (b"+!", good),
        ] {
            assert_eq!(parts(word), Parts { san: None, glyph });
        }
        assert_eq!(move_of(b"++"), Some((0, &b"++"[..])));
    }

    /// A word the reader reads as a move alone, or drops as a move number alone, is split so by [`parts`], and is no result: every word of up to four bytes from an alphabet of letters, digits, periods, glyphs, the bytes of results and stray bytes.
    #[test]
    fn a_move_alone_and_a_move_number_alone_are_split_as_any_word() {
        const ALPHABET: &[u8] = b"aeNO01.,!?p[]<>}-*/";
        let mut words = vec![Vec::new()];
        for _ in 0..4 {
            let longer: Vec<Vec<u8>> = words
                .iter()
                .filter(|word| word.len() == words.last().map_or(0, Vec::len))
                .flat_map(|word| {
                    ALPHABET.iter().map(|&byte| {
                        let mut longer = word.clone();
                        longer.push(byte);
                        longer
                    })
                })
                .collect();
            words.extend(longer);
        }
        let (mut moves, mut numbers) = (0_usize, 0_usize);
        for word in &words {
            let shown = word.escape_ascii();
            if is_move_alone(word) && !word.ends_with(b",") {
                assert_eq!(
                    parts(word),
                    Parts {
                        san: Some((0, word)),
                        glyph: None
                    },
                    "{shown}"
                );
                moves += 1;
            }
            if is_move_number_alone(word) {
                assert_eq!(parts(word), Parts { san: None, glyph: None }, "{shown}");
                numbers += 1;
            }
            if is_move_alone(word) || is_move_number_alone(word) {
                assert_eq!(GameResult::from_token(unannotated(word)), None, "{shown}");
            }
        }
        assert!(
            moves > 10_000 && numbers > 10,
            "{moves} moves and {numbers} move numbers alone"
        );
    }
}
