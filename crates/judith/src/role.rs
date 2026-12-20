//! What a piece is, whatever its colour.

/// The kind of a piece, independent of its colour: pawn, knight, bishop, rook, queen or king (FIDE Laws of Chess, Article 2.2).
///
/// A role and a [`Color`](crate::Color) make a [`Piece`](crate::Piece).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum Role {
    /// The pawn, which moves forward and captures diagonally.
    Pawn,
    /// The knight, which jumps.
    Knight,
    /// The bishop, which moves along diagonals.
    Bishop,
    /// The rook, which moves along files and ranks.
    Rook,
    /// The queen, which moves as a rook or a bishop.
    Queen,
    /// The king, which moves one square and must never be left in check.
    King,
}

impl Role {
    /// The role's place in `ALL` and in tables indexed by role: 0 for the pawn to 5 for the king.
    #[must_use]
    pub(crate) const fn index(self) -> usize {
        self as usize
    }

    /// The six roles, from the pawn to the king.
    pub const ALL: [Role; 6] = [
        Role::Pawn,
        Role::Knight,
        Role::Bishop,
        Role::Rook,
        Role::Queen,
        Role::King,
    ];
}

#[cfg(test)]
mod tests {
    use super::Role;

    #[test]
    fn a_role_index_is_its_place_in_all() {
        for (place, role) in Role::ALL.into_iter().enumerate() {
            assert_eq!(role.index(), place, "{role:?}");
        }
    }

    #[test]
    fn all_lists_the_six_roles_from_pawn_to_king() {
        assert_eq!(
            Role::ALL,
            [
                Role::Pawn,
                Role::Knight,
                Role::Bishop,
                Role::Rook,
                Role::Queen,
                Role::King
            ]
        );
    }
}
