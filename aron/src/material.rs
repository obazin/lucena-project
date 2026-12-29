//! The pieces each side has, and whether one material can still become another: captures only remove pieces, and only promotions add some.

use lucena::{Color, Material, Position, Role};

/// The pieces, as players count them: neither the king nor the pawns.
const PIECE_ROLES: [Role; 4] = [Role::Rook, Role::Knight, Role::Bishop, Role::Queen];

/// How many more pieces a later position may be searched with before it counts as out of reach: a margin for promotions, which add pieces.
const UNREACHABLE_PIECES_MARGIN: u8 = 3;

/// Counts of the pieces, and whether a searched material is out of reach.
pub trait MaterialCount {
    /// White's rooks, knights, bishops and queens.
    #[must_use]
    fn white_total_pieces(&self) -> u8;

    /// Black's rooks, knights, bishops and queens.
    #[must_use]
    fn black_total_pieces(&self) -> u8;

    /// The rooks, knights, bishops and queens of both sides.
    #[must_use]
    fn total_pieces_number(&self) -> u8;

    /// Whether `searched_material` has over three pieces more than this material, and so is taken as out of reach from it. It is a heuristic: more than three promotions could still reach it.
    #[must_use]
    fn unreachable_pieces_count(&self, searched_material: &Material) -> bool;

    /// Whether a side has more pawns in `searched_material` than in this material: no game leads there, since pawns are never added.
    #[must_use]
    fn unreachable_pawns_count(&self, searched_material: &Material) -> bool;

    /// How many pieces of `role` the side `color` has.
    #[must_use]
    fn pieces_count(&self, color: Color, role: Role) -> u8;
}

impl MaterialCount for Material {
    #[inline]
    fn white_total_pieces(&self) -> u8 {
        PIECE_ROLES.iter().map(|role| self.count(Color::White, *role)).sum()
    }

    #[inline]
    fn black_total_pieces(&self) -> u8 {
        PIECE_ROLES.iter().map(|role| self.count(Color::Black, *role)).sum()
    }

    #[inline]
    fn total_pieces_number(&self) -> u8 {
        self.black_total_pieces() + self.white_total_pieces()
    }

    #[inline]
    fn unreachable_pieces_count(&self, searched_material: &Material) -> bool {
        searched_material.total_pieces_number() > self.total_pieces_number() + UNREACHABLE_PIECES_MARGIN
    }

    #[inline]
    fn unreachable_pawns_count(&self, searched_material: &Material) -> bool {
        self.count(Color::White, Role::Pawn) < searched_material.count(Color::White, Role::Pawn)
            || self.count(Color::Black, Role::Pawn) < searched_material.count(Color::Black, Role::Pawn)
    }

    #[inline]
    fn pieces_count(&self, color: Color, role: Role) -> u8 {
        self.count(color, role)
    }
}

impl MaterialCount for Position {
    #[inline]
    fn white_total_pieces(&self) -> u8 {
        self.board().material().white_total_pieces()
    }

    #[inline]
    fn black_total_pieces(&self) -> u8 {
        self.board().material().black_total_pieces()
    }

    #[inline]
    fn total_pieces_number(&self) -> u8 {
        self.board().material().total_pieces_number()
    }

    #[inline]
    fn unreachable_pieces_count(&self, searched_material: &Material) -> bool {
        self.board().material().unreachable_pieces_count(searched_material)
    }

    #[inline]
    fn unreachable_pawns_count(&self, searched_material: &Material) -> bool {
        self.board().material().unreachable_pawns_count(searched_material)
    }

    #[inline]
    fn pieces_count(&self, color: Color, role: Role) -> u8 {
        self.board().material().pieces_count(color, role)
    }
}

#[cfg(test)]
mod tests {

    use crate::*;

    #[test]
    fn piece_count() {
        let e4c5 = "rnbqkbnr/pp1ppppp/8/2p5/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2";
        let position = position(e4c5);
        let white_pieces_count = position.white_total_pieces();
        let black_pieces_count = position.black_total_pieces();
        let pieces_count = position.total_pieces_number();
        assert!(white_pieces_count == 7 && black_pieces_count == 7 && pieces_count == 14);
    }

    #[test]
    //Position of Anand - Vachier-Lagrave after move 33 can not lead to beginning of the sicilian
    //But the opposite is possible (opening leading to end of game)
    fn unreachable_material() {
        // Position after 33rd move of Anand - Vachier-Lagrave, London Classic 2016 Round 2
        let game_fen = "6k1/1B3ppp/8/P1n2P2/6P1/2B4P/KPr5/8 b - - 0 33";
        let e4c5 = "rnbqkbnr/pp1ppppp/8/2p5/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2";
        let game_position = position(game_fen);
        let sicilian_after_move_one = position(e4c5);
        assert!(game_position.unreachable_pieces_count(&sicilian_after_move_one.board().material()));
        assert!(!sicilian_after_move_one.unreachable_pieces_count(&game_position.board().material()));
        assert!(game_position.unreachable_pawns_count(&sicilian_after_move_one.board().material()));
        assert!(!sicilian_after_move_one.unreachable_pawns_count(&game_position.board().material()));
    }
}
