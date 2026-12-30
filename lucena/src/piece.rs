//! A piece: a role of a colour.

use crate::{Color, Role};

/// A piece of one side, such as the white knight: a [`Color`] and a [`Role`].
///
/// A board holds pieces on its squares. In FEN a piece is one letter, uppercase for White and lowercase for Black (PGN standard §16.1.3.1).
///
/// ```
/// use lucena::{Color, Piece, Role};
///
/// let knight = Piece::new(Color::Black, Role::Knight);
/// assert_eq!(knight.fen_letter(), 'n');
/// assert_eq!(Piece::from_fen_letter('n'), Some(knight));
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct Piece {
    color: Color,
    role: Role,
}

impl Piece {
    /// The piece of `role` belonging to `color`.
    #[must_use]
    pub const fn new(color: Color, role: Role) -> Piece {
        Piece { color, role }
    }

    /// The side the piece belongs to.
    #[must_use]
    pub const fn color(self) -> Color {
        self.color
    }

    /// What kind of piece it is.
    #[must_use]
    pub const fn role(self) -> Role {
        self.role
    }

    /// The piece a FEN letter stands for: one of "PNBRQK" for White, "pnbrqk" for Black, or `None` for any other character.
    #[must_use]
    pub const fn from_fen_letter(letter: char) -> Option<Piece> {
        let color = if letter.is_ascii_uppercase() {
            Color::White
        } else {
            Color::Black
        };
        let role = match letter.to_ascii_lowercase() {
            'p' => Role::Pawn,
            'n' => Role::Knight,
            'b' => Role::Bishop,
            'r' => Role::Rook,
            'q' => Role::Queen,
            'k' => Role::King,
            _ => return None,
        };
        Some(Piece { color, role })
    }

    /// The place of the piece's letter among the twelve FEN letters, White's then Black's, each from the pawn to the king as PGN standard §16.1.3.1 gives them, "PNBRQKpnbrqk": from 0 (the white pawn) to 11 (the black king).
    ///
    /// ```
    /// use lucena::{Color, Piece, Role};
    ///
    /// assert_eq!(Piece::new(Color::White, Role::Pawn).fen_index(), 0);
    /// assert_eq!(Piece::new(Color::Black, Role::King).fen_index(), 11);
    /// ```
    #[must_use]
    pub const fn fen_index(self) -> u8 {
        let role = match self.role {
            Role::Pawn => 0,
            Role::Knight => 1,
            Role::Bishop => 2,
            Role::Rook => 3,
            Role::Queen => 4,
            Role::King => 5,
        };
        match self.color {
            Color::White => role,
            Color::Black => role + 6,
        }
    }

    /// The piece's FEN letter: uppercase for White, lowercase for Black.
    #[must_use]
    pub const fn fen_letter(self) -> char {
        let letter = match self.role {
            Role::Pawn => 'p',
            Role::Knight => 'n',
            Role::Bishop => 'b',
            Role::Rook => 'r',
            Role::Queen => 'q',
            Role::King => 'k',
        };
        match self.color {
            Color::White => letter.to_ascii_uppercase(),
            Color::Black => letter,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Piece;
    use crate::{Color, Role};

    /// The FEN letters of PGN standard §16.1.3.1: "PNBRQK" for White, "pnbrqk" for Black.
    const LETTERS: [(char, Color, Role); 12] = [
        ('P', Color::White, Role::Pawn),
        ('N', Color::White, Role::Knight),
        ('B', Color::White, Role::Bishop),
        ('R', Color::White, Role::Rook),
        ('Q', Color::White, Role::Queen),
        ('K', Color::White, Role::King),
        ('p', Color::Black, Role::Pawn),
        ('n', Color::Black, Role::Knight),
        ('b', Color::Black, Role::Bishop),
        ('r', Color::Black, Role::Rook),
        ('q', Color::Black, Role::Queen),
        ('k', Color::Black, Role::King),
    ];

    #[test]
    fn the_fen_index_of_a_piece_is_the_place_of_its_letter() {
        // The order in which PGN standard §16.1.3.1 gives the letters, White's then Black's.
        for (index, letter) in (0u8..).zip("PNBRQKpnbrqk".chars()) {
            let piece = Piece::from_fen_letter(letter).unwrap();
            assert_eq!(piece.fen_index(), index, "{letter}");
        }
    }

    #[test]
    fn a_piece_keeps_its_color_and_role() {
        let piece = Piece::new(Color::Black, Role::Knight);
        assert_eq!(piece.color(), Color::Black);
        assert_eq!(piece.role(), Role::Knight);
    }

    #[test]
    fn each_fen_letter_reads_as_its_piece() {
        for (letter, color, role) in LETTERS {
            assert_eq!(
                Piece::from_fen_letter(letter),
                Some(Piece::new(color, role)),
                "{letter}"
            );
        }
    }

    #[test]
    fn each_piece_writes_its_fen_letter() {
        for (letter, color, role) in LETTERS {
            assert_eq!(Piece::new(color, role).fen_letter(), letter);
        }
    }

    #[test]
    fn any_other_character_is_no_piece() {
        let letters: Vec<char> = LETTERS.iter().map(|(letter, _, _)| *letter).collect();
        for byte in 0..=127_u8 {
            let character = char::from(byte);
            if !letters.contains(&character) {
                assert_eq!(Piece::from_fen_letter(character), None, "{character:?}");
            }
        }
        for character in ['é', 'ß', '♔', '♟', 'Ｋ'] {
            assert_eq!(Piece::from_fen_letter(character), None, "{character:?}");
        }
    }
}
