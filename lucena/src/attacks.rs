//! Attack tables: the squares each piece attacks from each square.
//!
//! Finding checks and generating moves ask, again and again, which squares a piece attacks; the tables answer with one lookup. They are computed at compile time by `const fn`, so there is no initialisation at run time (`.claude/rules/performance.md`). They stay inside the crate: `lucena/docs/scope.md` leaves public attack tables out.

use crate::{Bitboard, Board, Color, File, Rank, Role, Square};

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
    PAWN_ATTACKS[color.index()][usize::from(square.index())]
}

mod magic_numbers;

use magic_numbers::{BISHOP_MAGIC_NUMBERS, ROOK_MAGIC_NUMBERS};

/// The eight directions a slider moves in, as (file, rank) steps: north, north-east, east, south-east, south, south-west, west, north-west.
const DIRECTIONS: [(i8, i8); 8] = [(0, 1), (1, 1), (1, 0), (1, -1), (0, -1), (-1, -1), (-1, 0), (-1, 1)];

/// The rook's four directions, as indices into `DIRECTIONS`: north, east, south, west.
const ROOK_DIRECTIONS: [usize; 4] = [0, 2, 4, 6];

/// The bishop's four directions, as indices into `DIRECTIONS`: the diagonals.
const BISHOP_DIRECTIONS: [usize; 4] = [1, 3, 5, 7];

/// The entries of the rook's table: 2 to the number of relevant squares, added over the 64 squares.
const ROOK_TABLE_SIZE: usize = 102_400;

/// The entries of the bishop's table, counted the same way.
const BISHOP_TABLE_SIZE: usize = 5_248;

/// For each direction and square, the squares from `square` to the edge of the board in that direction, `square` excluded.
const RAYS: [[Bitboard; 64]; 8] = {
    let mut rays = [[Bitboard::EMPTY; 64]; 8];
    let mut direction = 0;
    while direction < 8 {
        let (file_step, rank_step) = DIRECTIONS[direction];
        let mut index = 0;
        while index < 64 {
            let mut current = Square::ALL[index];
            while let Some(next) = current.offset(file_step, rank_step) {
                rays[direction][index] = rays[direction][index].with(next);
                current = next;
            }
            index += 1;
        }
        direction += 1;
    }
    rays
};

/// The squares a slider on `square` attacks in one direction: the ray up to its first occupied square, which it includes, or to the edge.
///
/// The first occupied square is the lowest set bit of the ray's blockers when the direction goes up the square indices, the highest when it goes down; the ray beyond it is that square's own ray in the same direction. No loop walks the ray: the tables call this for every occupancy of every square at compile time, and a walk would make that evaluation too long.
const fn ray_attacks(square: Square, occupied: Bitboard, direction: usize) -> Bitboard {
    let ray = RAYS[direction][square.index() as usize];
    let blockers = ray.bits() & occupied.bits();
    if blockers == 0 {
        return ray;
    }
    let (file_step, rank_step) = DIRECTIONS[direction];
    let upwards = rank_step > 0 || (rank_step == 0 && file_step > 0);
    let first = if upwards {
        blockers.trailing_zeros()
    } else {
        blockers.ilog2()
    };
    ray.difference(RAYS[direction][first as usize])
}

/// The squares a slider on `square` attacks along its four `directions`.
const fn slide(square: Square, occupied: Bitboard, directions: &[usize; 4]) -> Bitboard {
    ray_attacks(square, occupied, directions[0])
        .union(ray_attacks(square, occupied, directions[1]))
        .union(ray_attacks(square, occupied, directions[2]))
        .union(ray_attacks(square, occupied, directions[3]))
}

/// The squares whose occupancy changes a slider's attacks from `square`: its rays on an empty board, without the edge squares beyond its own file and rank, since a piece on the last square of a ray blocks nothing further.
const fn relevant_squares(square: Square, directions: &[usize; 4]) -> Bitboard {
    let back_ranks = Bitboard::from_rank(Rank::First).union(Bitboard::from_rank(Rank::Eighth));
    let side_files = Bitboard::from_file(File::A).union(Bitboard::from_file(File::H));
    let edges = back_ranks
        .difference(Bitboard::from_rank(square.rank()))
        .union(side_files.difference(Bitboard::from_file(square.file())));
    slide(square, Bitboard::EMPTY, directions).difference(edges)
}

/// Where one square's attacks sit in a slider's table: the relevant squares, the magic number, the shift that keeps the top bits of the product, and the first entry.
#[derive(Clone, Copy)]
struct Magic {
    relevant: Bitboard,
    number: u64,
    shift: u32,
    offset: usize,
}

impl Magic {
    /// The table entry holding the attacks when `occupied` holds the pieces on the board.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the shift keeps at most 12 bits of the product, an index below 4,096"
    )]
    const fn index(self, occupied: Bitboard) -> usize {
        let key = (occupied.bits() & self.relevant.bits()).wrapping_mul(self.number) >> self.shift;
        self.offset + key as usize
    }
}

/// The 64 squares' places in a slider's table, laid out from a1 to h8.
const fn magics(directions: &[usize; 4], numbers: &[u64; 64]) -> [Magic; 64] {
    let mut magics = [Magic {
        relevant: Bitboard::EMPTY,
        number: 0,
        shift: 0,
        offset: 0,
    }; 64];
    let mut offset = 0;
    let mut index = 0;
    while index < 64 {
        let relevant = relevant_squares(Square::ALL[index], directions);
        let bits = relevant.count();
        magics[index] = Magic {
            relevant,
            number: numbers[index],
            shift: 64 - bits,
            offset,
        };
        offset += 1 << bits;
        index += 1;
    }
    magics
}

/// Fills a slider's table for the squares of index `first` to `last`, `last` excluded, into `table`, which starts at the entries of `first`: for every square, each subset of its relevant squares (enumerated by the Carry-Rippler trick, Chess Programming Wiki, "Traversing Subsets of a Set") goes to its entry.
///
/// Returns `false`, and stops, at a destructive collision: two subsets with different attacks sent to one entry, which a wrong magic number would cause. The constants that call it assert the result, so a collision fails the build.
const fn fill_squares(
    table: &mut [Bitboard],
    first: usize,
    last: usize,
    directions: &[usize; 4],
    numbers: &[u64; 64],
) -> bool {
    let magics = magics(directions, numbers);
    let start = magics[first].offset;
    let mut index = first;
    while index < last {
        let square = Square::ALL[index];
        let magic = magics[index];
        let relevant = magic.relevant.bits();
        let mut subset: u64 = 0;
        loop {
            let occupied = Bitboard::from_bits(subset);
            let attacks = slide(square, occupied, directions);
            let entry = magic.index(occupied) - start;
            // A slider always attacks at least one square, so an empty entry is one not written yet.
            if !table[entry].is_empty() && table[entry].bits() != attacks.bits() {
                return false;
            }
            table[entry] = attacks;
            subset = subset.wrapping_sub(relevant) & relevant;
            if subset == 0 {
                break;
            }
        }
        index += 1;
    }
    true
}

/// Fills a slider's whole table, square by square from a1; `false` at a destructive collision.
const fn fill_table(table: &mut [Bitboard], directions: &[usize; 4], numbers: &[u64; 64]) -> bool {
    fill_squares(table, 0, 64, directions, numbers)
}

/// The rook's table entries for the squares of index `FIRST` to `LAST`, `LAST` excluded, of which there are `SIZE`.
///
/// The compiler counts the steps of each constant's evaluation and, past 2,000,000, stops the build, taking a long evaluation for an endless loop. The rook's whole table takes more, so it is filled in parts of 10,240 entries, each evaluated on its own: a rank, or half of the first and the last ranks, whose squares have more relevant squares. A part three times as large still evaluates under the limit.
struct RookPart<const FIRST: usize, const LAST: usize, const SIZE: usize>;

impl<const FIRST: usize, const LAST: usize, const SIZE: usize> RookPart<FIRST, LAST, SIZE> {
    const ENTRIES: [Bitboard; SIZE] = {
        let magics = magics(&ROOK_DIRECTIONS, &ROOK_MAGIC_NUMBERS);
        let end = if LAST == 64 {
            ROOK_TABLE_SIZE
        } else {
            magics[LAST].offset
        };
        assert!(
            end - magics[FIRST].offset == SIZE,
            "a part of the rook's table has the wrong size"
        );
        let mut entries = [Bitboard::EMPTY; SIZE];
        assert!(
            fill_squares(&mut entries, FIRST, LAST, &ROOK_DIRECTIONS, &ROOK_MAGIC_NUMBERS),
            "a rook's magic number sends two occupancies with different attacks to one entry"
        );
        entries
    };
}

/// Copies `part` into `table` from the entry `start`, and gives the entry after it.
const fn place(table: &mut [Bitboard], start: usize, part: &[Bitboard]) -> usize {
    let mut index = 0;
    while index < part.len() {
        table[start + index] = part[index];
        index += 1;
    }
    start + part.len()
}

static ROOK_MAGICS: [Magic; 64] = magics(&ROOK_DIRECTIONS, &ROOK_MAGIC_NUMBERS);
static BISHOP_MAGICS: [Magic; 64] = magics(&BISHOP_DIRECTIONS, &BISHOP_MAGIC_NUMBERS);

static ROOK_TABLE: [Bitboard; ROOK_TABLE_SIZE] = {
    let mut table = [Bitboard::EMPTY; ROOK_TABLE_SIZE];
    let mut start = 0;
    start = place(&mut table, start, &RookPart::<0, 4, 10240>::ENTRIES);
    start = place(&mut table, start, &RookPart::<4, 8, 10240>::ENTRIES);
    start = place(&mut table, start, &RookPart::<8, 16, 10240>::ENTRIES);
    start = place(&mut table, start, &RookPart::<16, 24, 10240>::ENTRIES);
    start = place(&mut table, start, &RookPart::<24, 32, 10240>::ENTRIES);
    start = place(&mut table, start, &RookPart::<32, 40, 10240>::ENTRIES);
    start = place(&mut table, start, &RookPart::<40, 48, 10240>::ENTRIES);
    start = place(&mut table, start, &RookPart::<48, 56, 10240>::ENTRIES);
    start = place(&mut table, start, &RookPart::<56, 60, 10240>::ENTRIES);
    start = place(&mut table, start, &RookPart::<60, 64, 10240>::ENTRIES);
    assert!(
        start == ROOK_TABLE_SIZE,
        "the parts of the rook's table do not cover it"
    );
    table
};

static BISHOP_TABLE: [Bitboard; BISHOP_TABLE_SIZE] = {
    let mut table = [Bitboard::EMPTY; BISHOP_TABLE_SIZE];
    assert!(
        fill_table(&mut table, &BISHOP_DIRECTIONS, &BISHOP_MAGIC_NUMBERS),
        "a bishop's magic number sends two occupancies with different attacks to one entry"
    );
    table
};

/// The squares a rook on `square` attacks when `occupied` holds the pieces on the board: along its file and rank, up to and including the first piece each way.
#[inline]
#[must_use]
pub(crate) fn rook_attacks(square: Square, occupied: Bitboard) -> Bitboard {
    ROOK_TABLE[ROOK_MAGICS[usize::from(square.index())].index(occupied)]
}

/// The squares a bishop on `square` attacks when `occupied` holds the pieces on the board: along its diagonals, up to and including the first piece each way.
#[inline]
#[must_use]
pub(crate) fn bishop_attacks(square: Square, occupied: Bitboard) -> Bitboard {
    BISHOP_TABLE[BISHOP_MAGICS[usize::from(square.index())].index(occupied)]
}

/// For each square, the squares a slider moving in `directions` attacks from it on an empty board.
const fn empty_board_rays(directions: &[usize; 4]) -> [Bitboard; 64] {
    let mut table = [Bitboard::EMPTY; 64];
    let mut index = 0;
    while index < 64 {
        table[index] = slide(Square::ALL[index], Bitboard::EMPTY, directions);
        index += 1;
    }
    table
}

static ROOK_RAYS: [Bitboard; 64] = empty_board_rays(&ROOK_DIRECTIONS);
static BISHOP_RAYS: [Bitboard; 64] = empty_board_rays(&BISHOP_DIRECTIONS);

/// The squares a rook on `square` attacks on an empty board: its file and rank, without it. One load, for the search of the sliders on a king's lines.
#[inline]
#[must_use]
pub(crate) fn rook_rays(square: Square) -> Bitboard {
    ROOK_RAYS[usize::from(square.index())]
}

/// The squares a bishop on `square` attacks on an empty board: its two diagonals, without it.
#[inline]
#[must_use]
pub(crate) fn bishop_rays(square: Square) -> Bitboard {
    BISHOP_RAYS[usize::from(square.index())]
}

/// The squares a queen on `square` attacks: a rook's and a bishop's together.
#[inline]
#[must_use]
pub(crate) fn queen_attacks(square: Square, occupied: Bitboard) -> Bitboard {
    rook_attacks(square, occupied) | bishop_attacks(square, occupied)
}

/// The pieces of `color` that attack `square` on `board`, the sliders blocked by every piece on it.
///
/// Each kind of piece is looked up from `square` itself: a knight attacks `square` exactly when a knight on `square` would attack it, a pawn of `color` exactly when a pawn of the other colour on `square` would attack it, and likewise for the others. Checks are found this way: the attackers of a king by the other side.
#[must_use]
pub(crate) fn attackers(board: &Board, square: Square, color: Color) -> Bitboard {
    attackers_through(board, square, color, board.occupied())
}

/// The pieces of `color` that attack `square` on `board`, the sliders blocked only by the pieces of `occupied`: with the king left out of it, the squares a king may not step to along the line of a slider checking it.
#[must_use]
pub(crate) fn attackers_through(board: &Board, square: Square, color: Color, occupied: Bitboard) -> Bitboard {
    let queens = board.by_role(Role::Queen);
    let candidates = (knight_attacks(square) & board.by_role(Role::Knight))
        | (king_attacks(square) & board.by_role(Role::King))
        | (pawn_attacks(color.opposite(), square) & board.by_role(Role::Pawn))
        | (rook_attacks(square, occupied) & (board.by_role(Role::Rook) | queens))
        | (bishop_attacks(square, occupied) & (board.by_role(Role::Bishop) | queens));
    candidates & board.by_color(color)
}

/// For each pair of squares on one file, rank or diagonal, the squares strictly between them, and the whole line through them, edge to edge: `[from][to]`, empty for squares not aligned. Built from `RAYS`: the squares between are those of the ray from `from` towards `to` that come before `to`; the line is that ray, the opposite one, and `from`.
static LINES: [[(Bitboard, Bitboard); 64]; 64] = {
    let mut lines = [[(Bitboard::EMPTY, Bitboard::EMPTY); 64]; 64];
    let mut from = 0;
    while from < 64 {
        let mut direction = 0;
        while direction < 8 {
            let ray = RAYS[direction][from];
            let whole = ray.union(RAYS[(direction + 4) % 8][from]).with(Square::ALL[from]);
            let mut to = 0;
            while to < 64 {
                let target = Square::ALL[to];
                if ray.contains(target) {
                    lines[from][to] = (ray.difference(RAYS[direction][to]).without(target), whole);
                }
                to += 1;
            }
            direction += 1;
        }
        from += 1;
    }
    lines
};

/// The squares strictly between `from` and `to` when they share a file, a rank or a diagonal; otherwise none.
///
/// A slider on `from` attacks `to` exactly when these squares are empty; a check by a slider is blocked by a piece moved onto one of them.
#[inline]
#[must_use]
pub(crate) fn between(from: Square, to: Square) -> Bitboard {
    LINES[usize::from(from.index())][usize::from(to.index())].0
}

/// The whole file, rank or diagonal through `from` and `to`, edge to edge, both included, when they share one; otherwise none.
///
/// A piece pinned to its king keeps to the line through both.
#[inline]
#[must_use]
pub(crate) fn line(from: Square, to: Square) -> Bitboard {
    LINES[usize::from(from.index())][usize::from(to.index())].1
}

#[cfg(test)]
mod tests {
    use super::{
        BISHOP_DIRECTIONS, BISHOP_MAGIC_NUMBERS, BISHOP_TABLE, BISHOP_TABLE_SIZE, KING_OFFSETS, KNIGHT_OFFSETS,
        PAWN_OFFSETS, ROOK_DIRECTIONS, ROOK_MAGIC_NUMBERS, ROOK_TABLE, ROOK_TABLE_SIZE, attackers, between,
        bishop_attacks, fill_table, king_attacks, knight_attacks, leaper_table, line, pawn_attacks, queen_attacks,
        relevant_squares, rook_attacks,
    };
    use crate::naive;
    use crate::random::Xorshift;
    use crate::{Bitboard, Board, Color, Piece, Role, Square};

    /// The empty-board rays are the slider attacks with no blocker, on every square, and they are the squares a rook or a bishop reaches by the geometry of the board alone: the same file or rank, or as many files as ranks away (FIDE Laws, Articles 3.3 and 3.4).
    #[test]
    fn the_empty_board_rays_are_the_slider_attacks_on_an_empty_board() {
        for square in Square::ALL {
            let mut same_line = Bitboard::EMPTY;
            let mut same_diagonal = Bitboard::EMPTY;
            for other in Square::ALL {
                let files = (i16::from(other.file().index()) - i16::from(square.file().index())).abs();
                let ranks = (i16::from(other.rank().index()) - i16::from(square.rank().index())).abs();
                if other != square && (files == 0 || ranks == 0) {
                    same_line.insert(other);
                }
                if other != square && files == ranks {
                    same_diagonal.insert(other);
                }
            }
            assert_eq!(super::rook_rays(square), same_line, "rook on {square}");
            assert_eq!(super::bishop_rays(square), same_diagonal, "bishop on {square}");
            assert_eq!(
                super::rook_rays(square),
                rook_attacks(square, Bitboard::EMPTY),
                "rook on {square}"
            );
            assert_eq!(
                super::bishop_rays(square),
                bishop_attacks(square, Bitboard::EMPTY),
                "bishop on {square}"
            );
        }
    }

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
            for color in [Color::White, Color::Black] {
                assert_eq!(
                    pawns[color.index()][usize::from(square.index())],
                    pawn_attacks(color, square),
                    "{color:?} {square}"
                );
            }
        }
    }

    /// The relevant occupancy bits of each square, a1 to h8, from the Chess Programming Wiki, "Magic Bitboards".
    const ROOK_BITS: [u32; 64] = [
        12, 11, 11, 11, 11, 11, 11, 12, //
        11, 10, 10, 10, 10, 10, 10, 11, //
        11, 10, 10, 10, 10, 10, 10, 11, //
        11, 10, 10, 10, 10, 10, 10, 11, //
        11, 10, 10, 10, 10, 10, 10, 11, //
        11, 10, 10, 10, 10, 10, 10, 11, //
        11, 10, 10, 10, 10, 10, 10, 11, //
        12, 11, 11, 11, 11, 11, 11, 12, //
    ];

    /// The same for the bishop.
    const BISHOP_BITS: [u32; 64] = [
        6, 5, 5, 5, 5, 5, 5, 6, //
        5, 5, 5, 5, 5, 5, 5, 5, //
        5, 5, 7, 7, 7, 7, 5, 5, //
        5, 5, 7, 9, 9, 7, 5, 5, //
        5, 5, 7, 9, 9, 7, 5, 5, //
        5, 5, 7, 7, 7, 7, 5, 5, //
        5, 5, 5, 5, 5, 5, 5, 5, //
        6, 5, 5, 5, 5, 5, 5, 6, //
    ];

    #[test]
    fn the_masks_hold_the_published_number_of_relevant_squares() {
        for square in Square::ALL {
            let index = usize::from(square.index());
            assert_eq!(
                relevant_squares(square, &ROOK_DIRECTIONS).count(),
                ROOK_BITS[index],
                "rook on {square}"
            );
            assert_eq!(
                relevant_squares(square, &BISHOP_DIRECTIONS).count(),
                BISHOP_BITS[index],
                "bishop on {square}"
            );
        }
        let entries = |bits: &[u32; 64]| bits.iter().map(|count| 1_usize << count).sum::<usize>();
        assert_eq!(entries(&ROOK_BITS), ROOK_TABLE_SIZE);
        assert_eq!(entries(&BISHOP_BITS), BISHOP_TABLE_SIZE);
        assert_eq!((ROOK_TABLE_SIZE, BISHOP_TABLE_SIZE), (102_400, 5_248));
    }

    /// Chess Programming Wiki, "Rook Attacks" and "Bishop Attacks": on an empty board a rook attacks 14 squares from anywhere, and the bishop attacks of the 64 squares add up to 560.
    #[test]
    fn on_an_empty_board_a_rook_attacks_14_squares_and_the_bishops_total_560() {
        for square in Square::ALL {
            assert_eq!(rook_attacks(square, Bitboard::EMPTY).count(), 14, "{square}");
        }
        let total: u32 = Square::ALL
            .into_iter()
            .map(|square| bishop_attacks(square, Bitboard::EMPTY).count())
            .sum();
        assert_eq!(total, 560);
    }

    #[test]
    fn a_slider_stops_at_the_first_piece_in_its_way() {
        let occupied = set(&[Square::E6, Square::C4, Square::G2, Square::B7]);
        assert_eq!(
            rook_attacks(Square::E4, occupied),
            set(&[
                Square::E5,
                Square::E6,
                Square::F4,
                Square::G4,
                Square::H4,
                Square::E3,
                Square::E2,
                Square::E1,
                Square::D4,
                Square::C4,
            ])
        );
        assert_eq!(
            bishop_attacks(Square::E4, occupied),
            set(&[
                Square::F5,
                Square::G6,
                Square::H7,
                Square::F3,
                Square::G2,
                Square::D3,
                Square::C2,
                Square::B1,
                Square::D5,
                Square::C6,
                Square::B7,
            ])
        );
        assert_eq!(
            queen_attacks(Square::E4, occupied),
            rook_attacks(Square::E4, occupied) | bishop_attacks(Square::E4, occupied)
        );
    }

    /// The rook's directions for `walk`, as (file, rank) steps.
    const STRAIGHT: [(i32, i32); 4] = [(0, 1), (1, 0), (0, -1), (-1, 0)];

    /// The bishop's directions for `walk`.
    const DIAGONAL: [(i32, i32); 4] = [(1, 1), (1, -1), (-1, -1), (-1, 1)];

    /// The squares a slider attacks, walked ray by ray on file and rank numbers: a reference written apart from the tables.
    fn walk(square: Square, occupied: Bitboard, directions: [(i32, i32); 4]) -> Bitboard {
        let mut attacks = Bitboard::EMPTY;
        for (file_step, rank_step) in directions {
            let (mut file, mut rank) = (i32::from(square.file().index()), i32::from(square.rank().index()));
            loop {
                file += file_step;
                rank += rank_step;
                let Some(target) = u8::try_from(rank * 8 + file)
                    .ok()
                    .filter(|_| (0..8).contains(&file) && (0..8).contains(&rank))
                    .and_then(Square::from_index)
                else {
                    break;
                };
                attacks.insert(target);
                if occupied.contains(target) {
                    break;
                }
            }
        }
        attacks
    }

    /// Every relevant occupancy of every square, 107,648 in all: each lookup the tables can be asked once the occupied squares are masked.
    #[test]
    fn the_lookups_equal_a_ray_walk_on_every_relevant_occupancy() {
        for square in Square::ALL {
            for (directions, steps, lookup) in [
                (
                    &ROOK_DIRECTIONS,
                    STRAIGHT,
                    rook_attacks as fn(Square, Bitboard) -> Bitboard,
                ),
                (&BISHOP_DIRECTIONS, DIAGONAL, bishop_attacks),
            ] {
                let relevant = relevant_squares(square, directions);
                let mut occupied = Bitboard::EMPTY;
                // The Carry-Rippler enumeration of the subsets of `relevant`, from the empty set back to it.
                loop {
                    assert_eq!(
                        lookup(square, occupied),
                        walk(square, occupied, steps),
                        "{square} with {occupied:?}"
                    );
                    occupied = Bitboard::from_bits(occupied.bits().wrapping_sub(relevant.bits()) & relevant.bits());
                    if occupied.is_empty() {
                        break;
                    }
                }
            }
        }
    }

    #[test]
    fn the_lookups_equal_a_ray_walk_on_random_occupancies() {
        let mut generator = Xorshift::new(0x0DDB_1A5E_5BAD_5EED);
        for square in Square::ALL {
            for round in 0..10_000 {
                // Dense, medium and sparse boards in turn.
                let bits = match round % 3 {
                    0 => generator.next() | generator.next(),
                    1 => generator.next(),
                    _ => generator.next() & generator.next() & generator.next(),
                };
                let occupied = Bitboard::from_bits(bits);
                let rook = walk(square, occupied, STRAIGHT);
                let bishop = walk(square, occupied, DIAGONAL);
                assert_eq!(
                    rook_attacks(square, occupied),
                    rook,
                    "rook on {square} with {occupied:?}"
                );
                assert_eq!(
                    bishop_attacks(square, occupied),
                    bishop,
                    "bishop on {square} with {occupied:?}"
                );
                assert_eq!(
                    queen_attacks(square, occupied),
                    rook | bishop,
                    "queen on {square} with {occupied:?}"
                );
            }
        }
    }

    /// Zero sends every occupancy to the square's first entry, so two occupancies with different attacks meet there: a destructive collision, reported rather than written.
    #[test]
    fn a_magic_number_that_collides_is_refused() {
        let mut rook = vec![Bitboard::EMPTY; ROOK_TABLE_SIZE];
        assert!(!fill_table(&mut rook, &ROOK_DIRECTIONS, &[0; 64]));
        let mut bishop = vec![Bitboard::EMPTY; BISHOP_TABLE_SIZE];
        assert!(!fill_table(&mut bishop, &BISHOP_DIRECTIONS, &[0; 64]));
    }

    /// The slider tables are built at compile time, which line coverage does not see; building them again at run time lets it see the builder. The ray-walk tests check the values.
    #[test]
    fn the_slider_tables_built_at_run_time_equal_the_compiled_ones() {
        let mut rook = vec![Bitboard::EMPTY; ROOK_TABLE_SIZE];
        assert!(fill_table(&mut rook, &ROOK_DIRECTIONS, &ROOK_MAGIC_NUMBERS));
        assert_eq!(rook[..], ROOK_TABLE[..]);
        let mut bishop = vec![Bitboard::EMPTY; BISHOP_TABLE_SIZE];
        assert!(fill_table(&mut bishop, &BISHOP_DIRECTIONS, &BISHOP_MAGIC_NUMBERS));
        assert_eq!(bishop[..], BISHOP_TABLE[..]);
    }

    #[test]
    fn the_attackers_of_a_square_are_the_pieces_whose_moves_reach_it() {
        let pieces: Vec<Piece> = [Color::White, Color::Black]
            .into_iter()
            .flat_map(|color| Role::ALL.map(|role| Piece::new(color, role)))
            .collect();
        let mut generator = Xorshift::new(0xA77A_C4E2_0000_0007);
        for _ in 0..300 {
            let mut board = Board::empty();
            let density = 2 + generator.below(6);
            for square in Square::ALL {
                if generator.below(density) == 0 {
                    board.set_piece(square, pieces[generator.below(pieces.len())]);
                }
            }
            for target in Square::ALL {
                for color in [Color::White, Color::Black] {
                    let expected: Bitboard = Square::ALL
                        .into_iter()
                        .filter(|&from| {
                            board.piece_at(from).is_some_and(|piece| {
                                piece.color() == color && naive::attacks(&board, piece, from, target)
                            })
                        })
                        .collect();
                    assert_eq!(
                        attackers(&board, target, color),
                        expected,
                        "{target} {color:?} {board:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn f3_is_attacked_from_e2_g2_and_g1_on_the_starting_board() {
        let board = Board::starting();
        assert_eq!(
            attackers(&board, Square::F3, Color::White),
            set(&[Square::E2, Square::G2, Square::G1])
        );
        assert_eq!(attackers(&board, Square::F3, Color::Black), Bitboard::EMPTY);
        assert_eq!(
            attackers(&board, Square::F6, Color::Black),
            set(&[Square::E7, Square::G7, Square::G8])
        );
    }

    /// The squares two squares share a line through, found by stepping from one towards the other: the steps of one square in each of the eight directions.
    fn walked_line(from: Square, to: Square) -> (Bitboard, Bitboard) {
        let file_delta = i32::from(to.file().index()) - i32::from(from.file().index());
        let rank_delta = i32::from(to.rank().index()) - i32::from(from.rank().index());
        let aligned = file_delta == 0 || rank_delta == 0 || file_delta.abs() == rank_delta.abs();
        if from == to || !aligned {
            return (Bitboard::EMPTY, Bitboard::EMPTY);
        }
        let step = (
            i8::try_from(file_delta.signum()).unwrap(),
            i8::try_from(rank_delta.signum()).unwrap(),
        );
        let mut between = Bitboard::EMPTY;
        let mut square = from.offset(step.0, step.1).unwrap();
        while square != to {
            between.insert(square);
            square = square.offset(step.0, step.1).unwrap();
        }
        let mut whole = Bitboard::from(from);
        for (file_step, rank_step) in [step, (-step.0, -step.1)] {
            let mut square = from;
            while let Some(next) = square.offset(file_step, rank_step) {
                whole.insert(next);
                square = next;
            }
        }
        (between, whole)
    }

    #[test]
    fn the_squares_between_and_the_line_equal_a_walk_for_every_pair() {
        for from in Square::ALL {
            for to in Square::ALL {
                let (expected_between, expected_line) = walked_line(from, to);
                assert_eq!(between(from, to), expected_between, "between {from} and {to}");
                assert_eq!(line(from, to), expected_line, "line through {from} and {to}");
            }
        }
    }

    #[test]
    fn the_squares_between_and_the_line_written_by_hand() {
        assert_eq!(between(Square::A1, Square::H8).count(), 6);
        assert_eq!(between(Square::E1, Square::H1), set(&[Square::F1, Square::G1]));
        assert_eq!(between(Square::E1, Square::F1), Bitboard::EMPTY);
        assert_eq!(between(Square::A1, Square::B3), Bitboard::EMPTY);
        assert_eq!(line(Square::B2, Square::D4), line(Square::H8, Square::A1));
        assert_eq!(line(Square::E2, Square::E7), Bitboard::from_file(crate::File::E));
        assert_eq!(line(Square::A1, Square::B3), Bitboard::EMPTY);
        assert_eq!(line(Square::C3, Square::C3), Bitboard::EMPTY);
    }
}
