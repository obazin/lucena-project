//! NAGs: the numeric annotation glyphs of the PGN standard, section 8.2.4.

use core::fmt::{self, Display, Formatter};

/// A numeric annotation glyph, `$` and a number from 0 to 255 in a movetext (PGN standard, section 8.2.4): `$1` a good move, `$2` a poor one, `$14` a slight advantage for White, and so on.
///
/// ```
/// use lucena_pgn::Nag;
///
/// assert_eq!(Nag::new(14).value(), 14);
/// assert_eq!(Nag::new(14).to_string(), "$14");
/// ```
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Nag(u8);

impl Nag {
    /// The NAG of number `value`.
    #[must_use]
    pub const fn new(value: u8) -> Nag {
        Nag(value)
    }

    /// Its number.
    #[must_use]
    pub const fn value(self) -> u8 {
        self.0
    }

    /// The NAG written as the digits after its `$`, if they are some and their number is at most 255.
    pub(crate) fn from_digits(digits: &[u8]) -> Option<Nag> {
        if digits.is_empty() {
            return None;
        }
        let mut value: u8 = 0;
        for &digit in digits {
            let digit = digit.checked_sub(b'0').filter(|digit| *digit <= 9)?;
            value = value.checked_mul(10)?.checked_add(digit)?;
        }
        Some(Nag(value))
    }
}

impl Display for Nag {
    /// Writes `$` and the number, as a movetext holds it.
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "${}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::Nag;

    /// The bounds of section 8.2.4, 0 and 255, leading zeros, and numbers past a byte however long.
    #[test]
    fn a_nag_is_read_from_at_most_255() {
        assert_eq!(Nag::from_digits(b"0"), Some(Nag::new(0)));
        assert_eq!(Nag::from_digits(b"255"), Some(Nag::new(255)));
        assert_eq!(Nag::from_digits(b"007"), Some(Nag::new(7)));
        assert_eq!(Nag::from_digits(b"256"), None);
        assert_eq!(Nag::from_digits(b"99999999999999999999"), None);
        assert_eq!(Nag::from_digits(b""), None);
        assert_eq!(Nag::from_digits(b"1a"), None);
    }
}
