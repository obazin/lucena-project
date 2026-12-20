//! Attack tables: the squares each piece attacks from each square.
//!
//! Finding checks and generating moves ask, again and again, which squares a piece attacks; the tables answer with one lookup. They are computed at compile time by `const fn`, so there is no initialisation at run time (`.claude/rules/performance.md`). They stay inside the crate: `docs/scope.md` leaves public attack tables out.
#![cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "position validation and move generation, the readers of these tables, come in later issues"
    )
)]

use crate::{Bitboard, Color, Square};

/// The eight jumps of a knight, as (file, rank) offsets.
const KNIGHT_OFFSETS: [(i8, i8); 8] = [(1, 2), (2, 1), (2, -1), (1, -2), (-1, -2), (-2, -1), (-2, 1), (-1, 2)];

/// The eight steps of a king, as (file, rank) offsets.
const KING_OFFSETS: [(i8, i8); 8] = [(0, 1), (1, 1), (1, 0), (1, -1), (0, -1), (-1, -1), (-1, 0), (-1, 1)];

/// The two captures of a white pawn (one rank up) and of a black pawn (one rank down), as (file, rank) offsets.
const PAWN_OFFSETS: [[(i8, i8); 2]; 2] = [[(-1, 1), (1, 1)], [(-1, -1), (1, -1)]];

/// For each square, the squares one of `offsets` reaches without leaving the board.
const fn leaper_table(offsets: &[(i8, i8)]) -> [Bitboard; 64] {
    let mut table = [Bitboard::EMPTY; 64];
    let mut index = 0;
    while index < 64 {
        let square = Square::ALL[index];
        let mut attacks = Bitboard::EMPTY;
        let mut offset = 0;
        while offset < offsets.len() {
            let (file_delta, rank_delta) = offsets[offset];
            if let Some(target) = square.offset(file_delta, rank_delta) {
                attacks = attacks.with(target);
            }
            offset += 1;
        }
        table[index] = attacks;
        index += 1;
    }
    table
}

static KNIGHT_ATTACKS: [Bitboard; 64] = leaper_table(&KNIGHT_OFFSETS);
static KING_ATTACKS: [Bitboard; 64] = leaper_table(&KING_OFFSETS);
static PAWN_ATTACKS: [[Bitboard; 64]; 2] = [leaper_table(&PAWN_OFFSETS[0]), leaper_table(&PAWN_OFFSETS[1])];

/// The squares a knight on `square` attacks.
#[inline]
#[must_use]
pub(crate) fn knight_attacks(square: Square) -> Bitboard {
    KNIGHT_ATTACKS[usize::from(square.index())]
}

/// The squares a king on `square` attacks.
#[inline]
#[must_use]
pub(crate) fn king_attacks(square: Square) -> Bitboard {
    KING_ATTACKS[usize::from(square.index())]
}

/// The squares a pawn of `color` on `square` attacks: the two squares diagonally in front of it, towards the opponent.
///
/// A pawn never stands on its own back rank, but the table holds those squares too: "which pawns of `color` attack this square" is the pawn attacks of the other colour from it.
#[inline]
#[must_use]
pub(crate) fn pawn_attacks(color: Color, square: Square) -> Bitboard {
    let side = match color {
        Color::White => 0,
        Color::Black => 1,
    };
    PAWN_ATTACKS[side][usize::from(square.index())]
}

#[cfg(test)]
mod tests {
    use super::{KING_OFFSETS, KNIGHT_OFFSETS, PAWN_OFFSETS, king_attacks, knight_attacks, leaper_table, pawn_attacks};
    use crate::{Bitboard, Color, Square};

    fn set(squares: &[Square]) -> Bitboard {
        squares.iter().copied().collect()
    }

    /// Chess Programming Wiki, "Knight Pattern": the knight attacks of the 64 squares of an empty board add up to 336.
    #[test]
    fn the_knight_attacks_of_all_squares_total_336() {
        let total: u32 = Square::ALL
            .into_iter()
            .map(|square| knight_attacks(square).count())
            .sum();
        assert_eq!(total, 336);
    }

    /// Chess Programming Wiki, "King Pattern": the king attacks of the 64 squares of an empty board add up to 420.
    #[test]
    fn the_king_attacks_of_all_squares_total_420() {
        let total: u32 = Square::ALL.into_iter().map(|square| king_attacks(square).count()).sum();
        assert_eq!(total, 420);
    }

    #[test]
    fn a_knight_and_a_king_attack_the_squares_written_by_hand() {
        assert_eq!(knight_attacks(Square::A1), set(&[Square::B3, Square::C2]));
        assert_eq!(
            knight_attacks(Square::E4),
            set(&[
                Square::D6,
                Square::F6,
                Square::G5,
                Square::G3,
                Square::F2,
                Square::D2,
                Square::C3,
                Square::C5
            ])
        );
        assert_eq!(knight_attacks(Square::H8), set(&[Square::G6, Square::F7]));
        assert_eq!(
            king_attacks(Square::E1),
            set(&[Square::D1, Square::D2, Square::E2, Square::F2, Square::F1])
        );
        assert_eq!(king_attacks(Square::A8), set(&[Square::B8, Square::A7, Square::B7]));
    }

    #[test]
    fn a_pawn_attacks_diagonally_forward() {
        assert_eq!(pawn_attacks(Color::White, Square::E4), set(&[Square::D5, Square::F5]));
        assert_eq!(pawn_attacks(Color::White, Square::A2), set(&[Square::B3]));
        assert_eq!(pawn_attacks(Color::White, Square::H2), set(&[Square::G3]));
        assert_eq!(pawn_attacks(Color::Black, Square::E5), set(&[Square::D4, Square::F4]));
        assert_eq!(pawn_attacks(Color::Black, Square::A7), set(&[Square::B6]));
        assert_eq!(pawn_attacks(Color::White, Square::E8), Bitboard::EMPTY);
        assert_eq!(pawn_attacks(Color::Black, Square::E1), Bitboard::EMPTY);
    }

    /// No pawn stands on its own back rank, but the table holds those squares: the pawns of one colour that attack a square are the pawn attacks of the other colour from it, and a square on rank 1 is attacked by black pawns on rank 2.
    #[test]
    fn the_back_rank_entries_hold_the_reverse_lookups() {
        assert_eq!(pawn_attacks(Color::White, Square::E1), set(&[Square::D2, Square::F2]));
        assert_eq!(pawn_attacks(Color::White, Square::A1), set(&[Square::B2]));
        assert_eq!(pawn_attacks(Color::Black, Square::E8), set(&[Square::D7, Square::F7]));
        assert_eq!(pawn_attacks(Color::Black, Square::A8), set(&[Square::B7]));
        assert_eq!(pawn_attacks(Color::Black, Square::H8), set(&[Square::G7]));
    }

    /// The tables are built at compile time, which line coverage does not see; building them again at run time lets it see the builder. The tests above check the values.
    #[test]
    fn the_leaper_tables_built_at_run_time_equal_the_compiled_ones() {
        let knight = leaper_table(&KNIGHT_OFFSETS);
        let king = leaper_table(&KING_OFFSETS);
        let pawns = [leaper_table(&PAWN_OFFSETS[0]), leaper_table(&PAWN_OFFSETS[1])];
        for square in Square::ALL {
            assert_eq!(knight[usize::from(square.index())], knight_attacks(square), "{square}");
            assert_eq!(king[usize::from(square.index())], king_attacks(square), "{square}");
            for (table, color) in pawns.iter().zip([Color::White, Color::Black]) {
                assert_eq!(
                    table[usize::from(square.index())],
                    pawn_attacks(color, square),
                    "{color:?} {square}"
                );
            }
        }
    }
}
