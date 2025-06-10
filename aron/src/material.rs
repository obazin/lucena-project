use crate::Chess;
use shakmaty::{ByColor, ByRole, Position};

pub type BoardMaterial = ByColor<ByRole<u8>>;

pub trait MaterialCount {
    fn white_total_pieces(&self) -> u8;
    fn black_total_pieces(&self) -> u8;
    fn total_pieces_number(&self) -> u8;
    fn unreachable_pieces_count(&self, searched_material: &BoardMaterial) -> bool;
    fn unreachable_pawns_count(&self, searched_material: &BoardMaterial) -> bool;
}

impl MaterialCount for BoardMaterial {
    fn white_total_pieces(&self) -> u8 {
        self.white.rook + self.white.knight + self.white.bishop + self.white.queen
    }

    fn black_total_pieces(&self) -> u8 {
        self.black.rook + self.black.knight + self.black.bishop + self.black.queen
    }

    fn total_pieces_number(&self) -> u8 {
        self.black_total_pieces() + self.white_total_pieces()
    }

    fn unreachable_pieces_count(&self, searched_material: &BoardMaterial) -> bool {
        let diff = searched_material.total_pieces_number() as i8 - self.total_pieces_number() as i8;
        //if there is more than 3 pieces more in searched position than in self, searched position
        //is impossible to reach
        diff > 3
    }

    fn unreachable_pawns_count(&self, searched_material: &BoardMaterial) -> bool {
        self.white.pawn < searched_material.white.pawn
            || self.black.pawn < searched_material.black.pawn
    }
}

impl MaterialCount for Chess {
    fn white_total_pieces(&self) -> u8 {
        self.board().material().white_total_pieces()
    }

    fn black_total_pieces(&self) -> u8 {
        self.board().material().black_total_pieces()
    }

    fn total_pieces_number(&self) -> u8 {
        self.board().material().total_pieces_number()
    }

    fn unreachable_pieces_count(&self, searched_material: &ByColor<ByRole<u8>>) -> bool {
        self.board()
            .material()
            .unreachable_pieces_count(searched_material)
    }

    fn unreachable_pawns_count(&self, searched_material: &ByColor<ByRole<u8>>) -> bool {
        self.board()
            .material()
            .unreachable_pawns_count(searched_material)
    }
}
