use crate::Chess;
use shakmaty::{ByColor, ByRole, Color, Position, Role};

pub type BoardMaterial = ByColor<ByRole<u8>>;

pub trait MaterialCount {
    fn white_total_pieces(&self) -> u8;
    fn black_total_pieces(&self) -> u8;
    fn total_pieces_number(&self) -> u8;
    fn unreachable_pieces_count(&self, searched_material: &BoardMaterial) -> bool;
    fn unreachable_pawns_count(&self, searched_material: &BoardMaterial) -> bool;
    fn pieces_count(&self, color: Color, role: Role) -> u8;
}

impl MaterialCount for BoardMaterial {
    #[inline]
    //Count only 'real pieces' : Rook, Knight, Bishop, Queen
    fn white_total_pieces(&self) -> u8 {
        self.white.rook + self.white.knight + self.white.bishop + self.white.queen
    }

    #[inline]
    //Count only 'real pieces' : Rook, Knight, Bishop, Queen
    fn black_total_pieces(&self) -> u8 {
        self.black.rook + self.black.knight + self.black.bishop + self.black.queen
    }

    #[inline]
    fn total_pieces_number(&self) -> u8 {
        self.black_total_pieces() + self.white_total_pieces()
    }

    #[inline]
    fn unreachable_pieces_count(&self, searched_material: &BoardMaterial) -> bool {
        let diff = searched_material.total_pieces_number() as i8 - self.total_pieces_number() as i8;
        //if there is more than 3 pieces more in searched position than in self, searched position
        //is impossible to reach
        diff > 3
    }

    #[inline]
    fn unreachable_pawns_count(&self, searched_material: &BoardMaterial) -> bool {
        self.white.pawn < searched_material.white.pawn
            || self.black.pawn < searched_material.black.pawn
    }

    #[inline]
    fn pieces_count(&self, color: Color, role: Role) -> u8 {
        let side = match color {
            Color::White => self.white,
            Color::Black => self.black,
        };
        match role {
            Role::Pawn => side.pawn,
            Role::Rook => side.rook,
            Role::Knight => side.knight,
            Role::Bishop => side.bishop,
            Role::Queen => side.queen,
            Role::King => side.king,
        }
    }
}

impl MaterialCount for Chess {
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
    fn unreachable_pieces_count(&self, searched_material: &BoardMaterial) -> bool {
        self.board()
            .material()
            .unreachable_pieces_count(searched_material)
    }

    #[inline]
    fn unreachable_pawns_count(&self, searched_material: &BoardMaterial) -> bool {
        self.board()
            .material()
            .unreachable_pawns_count(searched_material)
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
    fn test_piece_count() {
        let e4c5 = "rnbqkbnr/pp1ppppp/8/2p5/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2";
        let position = position_from_str(e4c5).unwrap();
        let white_pieces_count = position.white_total_pieces();
        let black_pieces_count = position.black_total_pieces();
        let pieces_count = position.total_pieces_number();
        assert!(white_pieces_count == 7 && black_pieces_count == 7 && pieces_count == 14);
    }

    #[test]
    //Position of Anand - Vachier-Lagrave after move 33 can not lead to beginning of the sicilian
    //But the opposite is possible (opening leading to end of game)
    fn test_unreachable_material() {
        // Position after 33rd move of Anand - Vachier-Lagrave, London Classic 2016 Round 2
        let game_fen = "6k1/1B3ppp/8/P1n2P2/6P1/2B4P/KPr5/8 b - - 0 33";
        let e4c5 = "rnbqkbnr/pp1ppppp/8/2p5/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2";
        let game_position = position_from_str(game_fen).unwrap();
        let sicilian_after_move_one = position_from_str(e4c5).unwrap();
        assert!(
            game_position.unreachable_pieces_count(&sicilian_after_move_one.board().material())
        );
        assert!(
            !sicilian_after_move_one.unreachable_pieces_count(&game_position.board().material())
        );
        assert!(game_position.unreachable_pawns_count(&sicilian_after_move_one.board().material()));
        assert!(
            !sicilian_after_move_one.unreachable_pawns_count(&game_position.board().material())
        );
    }
}
