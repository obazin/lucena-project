//! Zobrist hashing: a 64-bit value standing for a position, on the PolyGlot key table.
//!
//! A program that stores positions, finds repetitions or looks a position up in an opening book compares hashes instead of whole positions. judith's hash is the exclusive or of one key of the PolyGlot book format for each piece on its square, each castling right held, the en passant file when a capture there is legal, and White to move, so its values are those PolyGlot books are indexed by (`docs/decisions/0009-the-zobrist-hash-is-polyglot-s-with-a-legal-en-passant.md`). A [`Zobrist`] is read from a position with `Position::zobrist`.

use core::fmt::{self, Formatter, LowerHex};

/// The Zobrist hash of a position, on the PolyGlot key table: equal for positions with the same pieces on the same squares, the same side to move, the same castling rights and the same legal en passant capture, and different, almost always, otherwise.
///
/// It is stored as its number ([`Zobrist::value`]) or its 8 big-endian bytes ([`Zobrist::to_be_bytes`]), and built back from either; `{:x}` writes it as 16 hexadecimal digits, as the PolyGlot format writes its keys. The definition is frozen from judith's first release: a stored hash keeps its meaning.
///
/// ```
/// use judith::Zobrist;
///
/// let hash = Zobrist::from(0x463b_9618_1691_fc9c);
/// assert_eq!(hash.to_be_bytes(), [0x46, 0x3b, 0x96, 0x18, 0x16, 0x91, 0xfc, 0x9c]);
/// assert_eq!(Zobrist::from_be_bytes(hash.to_be_bytes()), hash);
/// assert_eq!(u64::from(hash), 0x463b_9618_1691_fc9c);
/// assert_eq!(format!("{hash:x}"), "463b96181691fc9c");
/// ```
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Zobrist(u64);

impl Zobrist {
    /// The hash as a number.
    #[must_use]
    pub const fn value(self) -> u64 {
        self.0
    }

    /// The hash as 8 bytes, the most significant first, as PolyGlot books store their keys.
    #[must_use]
    pub const fn to_be_bytes(self) -> [u8; 8] {
        self.0.to_be_bytes()
    }

    /// The hash whose 8 bytes, the most significant first, are `bytes`: one stored with [`Zobrist::to_be_bytes`], or read from a PolyGlot book entry.
    #[must_use]
    pub const fn from_be_bytes(bytes: [u8; 8]) -> Zobrist {
        Zobrist(u64::from_be_bytes(bytes))
    }
}

impl From<u64> for Zobrist {
    /// The hash whose number is `value`: one stored with [`Zobrist::value`].
    fn from(value: u64) -> Zobrist {
        Zobrist(value)
    }
}

impl From<Zobrist> for u64 {
    /// The hash as a number, as [`Zobrist::value`] gives it.
    fn from(hash: Zobrist) -> u64 {
        hash.0
    }
}

impl LowerHex for Zobrist {
    /// The hash as 16 lowercase hexadecimal digits, zeros kept in front (`00fdd303c946bdd9`), after `0x` with `{:#x}`.
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        if formatter.alternate() {
            write!(formatter, "{:#018x}", self.0)
        } else {
            write!(formatter, "{:016x}", self.0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Zobrist;

    /// The hash of the starting position, as the PolyGlot book format publishes it (<http://hgm.nubati.net/book_format.html>, "Test data"), and its bytes written out by hand, the most significant first.
    const STARTING: u64 = 0x463b_9618_1691_fc9c;
    const STARTING_BYTES: [u8; 8] = [0x46, 0x3b, 0x96, 0x18, 0x16, 0x91, 0xfc, 0x9c];

    #[test]
    fn the_number_is_given_back() {
        assert_eq!(Zobrist::from(STARTING).value(), STARTING);
        assert_eq!(u64::from(Zobrist::from(STARTING)), STARTING);
        assert_eq!(Zobrist::from(u64::MAX).value(), u64::MAX);
    }

    #[test]
    fn the_bytes_are_big_endian() {
        assert_eq!(Zobrist::from(STARTING).to_be_bytes(), STARTING_BYTES);
        assert_eq!(Zobrist::from_be_bytes(STARTING_BYTES), Zobrist::from(STARTING));
        assert_eq!(Zobrist::from_be_bytes([0, 0, 0, 0, 0, 0, 0, 1]).value(), 1);
    }

    /// The hash after 1. e4 d5 2. e5 f5 3. Ke2 Kf7 on the same page, whose first digits are zeros.
    #[test]
    fn the_hexadecimal_form_has_sixteen_digits() {
        assert_eq!(format!("{:x}", Zobrist::from(STARTING)), "463b96181691fc9c");
        assert_eq!(
            format!("{:x}", Zobrist::from(0x00fd_d303_c946_bdd9)),
            "00fdd303c946bdd9"
        );
        assert_eq!(
            format!("{:#x}", Zobrist::from(0x00fd_d303_c946_bdd9)),
            "0x00fdd303c946bdd9"
        );
        assert_eq!(format!("{:x}", Zobrist::from(0)), "0000000000000000");
    }
}
