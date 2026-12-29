//! A fixed-seed random number generator for the tests: random boards and sets, the same on every run (`.claude/rules/testing.md`).

use crate::{Board, CastlingRights, CastlingSide, Color, File, Piece, Rank, Role, Setup, Square};

/// The xorshift64 generator (George Marsaglia, "Xorshift RNGs", 2003): a seed gives a fixed sequence.
pub(crate) struct Xorshift(u64);

impl Xorshift {
    /// The generator from `seed`, which must not be zero: zero would give zero forever.
    pub(crate) const fn new(seed: u64) -> Xorshift {
        assert!(seed != 0, "a xorshift seed must not be zero");
        Xorshift(seed)
    }

    /// The next number of the sequence.
    pub(crate) fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// A number below `bound`, which must not be zero, for picking from a list of `bound` items.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the remainder is below bound, which is a usize"
    )]
    pub(crate) fn below(&mut self, bound: usize) -> usize {
        (self.next() % bound as u64) as usize
    }
}

/// A random setup, most of them refused by validation: pieces scattered at a random density, sometimes many pawns, usually one king a side, often at home with rooks in the corners, random castling rights and sometimes an en passant square on rank 3 or 6. Every kind of [`PositionError`](crate::PositionError) is met among them.
pub(crate) fn random_setup(generator: &mut Xorshift) -> Setup {
    const COLORS: [Color; 2] = [Color::White, Color::Black];
    let others: Vec<Piece> = COLORS
        .into_iter()
        .flat_map(|color| {
            [Role::Pawn, Role::Knight, Role::Bishop, Role::Rook, Role::Queen].map(|role| Piece::new(color, role))
        })
        .collect();
    let mut board = Board::empty();
    let density = 2 + generator.below(12);
    let pawn_heavy = generator.below(4) == 0;
    for square in Square::ALL {
        let piece = if pawn_heavy && generator.below(2) == 0 {
            Piece::new(COLORS[generator.below(2)], Role::Pawn)
        } else {
            others[generator.below(others.len())]
        };
        let back_rank = matches!(square.rank(), Rank::First | Rank::Eighth);
        let pawn_allowed = piece.role() != Role::Pawn || !back_rank || generator.below(8) == 0;
        if generator.below(density) == 0 && pawn_allowed {
            board.set_piece(square, piece);
        }
    }
    for color in COLORS {
        let kings = match generator.below(12) {
            0 => 0,
            1 => 2,
            _ => 1,
        };
        for _ in 0..kings {
            let home = if color == Color::White { Square::E1 } else { Square::E8 };
            let square = if generator.below(3) == 0 {
                home
            } else {
                Square::ALL[generator.below(64)]
            };
            board.set_piece(square, Piece::new(color, Role::King));
        }
    }
    if generator.below(2) == 0 {
        for (square, piece) in [
            (Square::A1, Piece::new(Color::White, Role::Rook)),
            (Square::H1, Piece::new(Color::White, Role::Rook)),
            (Square::A8, Piece::new(Color::Black, Role::Rook)),
            (Square::H8, Piece::new(Color::Black, Role::Rook)),
        ] {
            if generator.below(2) == 0 {
                board.set_piece(square, piece);
            }
        }
    }
    let mut setup = Setup::starting();
    setup.set_board(board);
    setup.set_side_to_move(if generator.below(2) == 0 {
        Color::White
    } else {
        Color::Black
    });
    let mut rights = CastlingRights::NONE;
    for color in COLORS {
        for side in [CastlingSide::King, CastlingSide::Queen] {
            if generator.below(6) == 0 {
                rights.insert(color, side);
            }
        }
    }
    setup.set_castling_rights(rights);
    if generator.below(5) == 0 {
        let rank = if generator.below(2) == 0 {
            Rank::Third
        } else {
            Rank::Sixth
        };
        setup
            .set_en_passant_square(Some(Square::new(File::ALL[generator.below(8)], rank)))
            .unwrap();
    }
    setup
}
