//! Text nobody controls, read by every reader of lucena (`.claude/rules/testing.md`): random input and mutated valid texts from fixed seeds must not panic, and what is read must be written back to a text that reads the same. The properties are those of the fuzz targets of `lucena/fuzz/`.

use lucena::{Position, San, Uci};

mod properties {
    pub(crate) mod epd;
    pub(crate) mod fen;
    pub(crate) mod san;
    pub(crate) mod uci;
}
use properties::{epd, fen, san, uci};

/// The number of inputs of each kind a reader is given.
const INPUTS: usize = 20_000;

/// The six positions of the Chess Programming Wiki's "Perft Results", its position 4 mirrored, then an en passant capture for each side, one that its pin forbids, a check, a double check and pawns about to promote: both castlings, promotions, captures and pins among them.
const FENS: [&str; 13] = [
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
    "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
    "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
    "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
    "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
    "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
    "r2q1rk1/pP1p2pp/Q4n2/bbp1p3/Np6/1B3NBn/pPPP1PPP/R3K2R b KQ - 0 1",
    "rnbqkbnr/ppp1p1pp/8/3pPp2/8/8/PPPP1PPP/RNBQKBNR w KQkq f6 0 3",
    "rnbqkbnr/pppp1ppp/8/8/3Pp3/8/PPP1PPPP/RNBQKBNR b KQkq d3 0 3",
    "8/8/8/8/k2Pp2Q/8/8/3K4 b - d3 0 1",
    "rnbqk1nr/pppp1ppp/8/4p3/1b1PP3/8/PPP2PPP/RNBQKBNR w KQkq - 1 3",
    "4k3/8/5N2/8/8/8/8/4RK2 b - - 0 1",
    "n1n5/PPPk4/8/8/8/8/4Kppp/5N1N b - - 0 1",
];

/// Records with operations: a move, numbers, strings with blanks and semicolons, and clocks.
const EPDS: [&str; 5] = [
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq -",
    "2rr3k/pp3pp1/1nnqbN1p/3pN3/2pP4/2P3Q1/PPB4P/R4RK1 w - - bm Qg6; id \"WAC.001\";",
    "r1b1k2r/ppppnppp/2n2q2/2b5/3NP3/2P1B3/PP3PPP/RN1QKB1R w KQkq - hmvc 3; fmvn 8;",
    "8/8/8/8/k2Pp2Q/8/8/3K4 b - d3 acd 12; ce -50; c0 \"a; b\"; draw_offer;",
    "4k3/8/8/8/8/8/8/4K2R w K - bm O-O Rh7; pv Rh7 Kd8;",
];

/// A xorshift generator from a fixed seed: the inputs are the same at every run.
struct Generator(u64);

impl Generator {
    const fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// A number below `bound`, which is at least 1.
    fn below(&mut self, bound: usize) -> usize {
        let bound = u64::try_from(bound).unwrap_or(u64::MAX).max(1);
        usize::try_from(self.next() % bound).unwrap_or(0)
    }

    /// A byte of `alphabet`, or any byte one time in eight.
    fn byte(&mut self, alphabet: &[u8]) -> u8 {
        if self.below(8) == 0 {
            self.next().to_le_bytes()[0]
        } else {
            alphabet[self.below(alphabet.len())]
        }
    }

    /// Up to `longest` bytes, most of them of `alphabet`.
    fn bytes(&mut self, alphabet: &[u8], longest: usize) -> Vec<u8> {
        (0..self.below(longest + 1)).map(|_| self.byte(alphabet)).collect()
    }

    /// `text` changed one to three times: a byte replaced or one of its bits flipped, the text cut, a short run of bytes inserted, or a slice of it copied elsewhere.
    fn mutate(&mut self, text: &[u8], alphabet: &[u8]) -> Vec<u8> {
        let mut input = text.to_vec();
        for _ in 0..=self.below(3) {
            let length = input.len();
            match self.below(5) {
                0 if length > 0 => {
                    let index = self.below(length);
                    input[index] = self.byte(alphabet);
                }
                1 if length > 0 => {
                    let index = self.below(length);
                    input[index] ^= 1 << self.below(8);
                }
                2 => input.truncate(self.below(length + 1)),
                3 => {
                    let place = self.below(length + 1);
                    let run = self.bytes(alphabet, 4);
                    input.splice(place..place, run);
                }
                4 if length > 0 => {
                    let start = self.below(length);
                    let end = start + 1 + self.below((length - start).min(16));
                    let copy = input[start..end].to_vec();
                    let place = self.below(length + 1);
                    input.splice(place..place, copy);
                }
                _ => {}
            }
        }
        input
    }
}

/// Gives `check` random texts then mutations of `texts`; the number of readings that accepted a mutation.
fn read_texts(seed: u64, texts: &[&str], alphabet: &[u8], check: impl Fn(&str) -> usize) -> usize {
    let mut generator = Generator(seed);
    for _ in 0..INPUTS {
        check(&String::from_utf8_lossy(&generator.bytes(alphabet, 96)));
    }
    (0..INPUTS)
        .map(|index| {
            let text = texts[index % texts.len()].as_bytes();
            check(&String::from_utf8_lossy(&generator.mutate(text, alphabet)))
        })
        .sum()
}

/// Gives `check` random words then mutations of the legal moves of each position as `write` writes them, each in that position; the number of moves given for the mutations.
#[expect(clippy::unwrap_used, reason = "a position of FENS lucena refuses fails the test")]
fn read_moves(
    seed: u64,
    alphabet: &[u8],
    write: impl Fn(&Position) -> Vec<String>,
    check: impl Fn(&[u8], &Position) -> usize,
) -> usize {
    let mut generator = Generator(seed);
    let positions: Vec<(Position, Vec<String>)> = FENS
        .iter()
        .map(|fen| {
            let position = Position::from_fen(fen).unwrap();
            (position, write(&position))
        })
        .collect();
    for index in 0..INPUTS {
        check(&generator.bytes(alphabet, 10), &positions[index % positions.len()].0);
    }
    (0..INPUTS)
        .map(|index| {
            let (position, moves) = &positions[index % positions.len()];
            let text = &moves[generator.below(moves.len())];
            check(&generator.mutate(text.as_bytes(), alphabet), position)
        })
        .sum()
}

#[test]
fn a_fen_read_is_written_to_a_text_that_reads_the_same() {
    for text in FENS {
        assert_eq!(fen::check(text), 4, "{text}");
    }
    let accepted = read_texts(
        0x9E37_79B9_7F4A_7C15,
        &FENS,
        b"pnbrqkPNBRQK12345678/ wb-abcdefgh0369",
        fen::check,
    );
    assert!(accepted > INPUTS / 10, "{accepted} readings accepted");
}

#[test]
fn an_epd_read_is_written_to_a_text_that_reads_the_same() {
    for text in EPDS {
        assert_eq!(epd::check(text), 2, "{text}");
    }
    let accepted = read_texts(
        0xD1B5_4A32_D192_ED03,
        &EPDS,
        b"pnbrqkPNBRQK12345678/ wb-;\"_ \tacdhmvfn",
        epd::check,
    );
    assert!(accepted > INPUTS / 10, "{accepted} readings accepted");
}

#[test]
fn a_san_read_gives_a_legal_move_whose_san_reads_back_to_it() {
    let write = |position: &Position| -> Vec<String> {
        let moves = position.legal_moves();
        moves
            .iter()
            .map(|chess_move| San::from_move(position, chess_move).to_string())
            .collect()
    };
    let given = read_moves(
        0xA076_1D64_78BD_642F,
        b"KQRBNabcdefgh12345678x=+#O-0qrbn",
        write,
        san::check,
    );
    assert!(given > INPUTS / 10, "{given} moves given");
}

#[test]
fn a_uci_move_or_a_square_read_is_written_as_it_was() {
    let write = |position: &Position| -> Vec<String> {
        let moves = position.legal_moves();
        moves
            .iter()
            .map(|chess_move| Uci::from_move(chess_move).to_string())
            .collect()
    };
    let given = read_moves(0xE703_7ED1_A0B4_28DB, b"abcdefgh12345678qrbn", write, uci::check);
    assert!(given > INPUTS / 50, "{given} moves given");
}
