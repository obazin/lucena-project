//! The number of legal moves of published positions, read through the public API.

use judith::Position;

/// The positions of the Chess Programming Wiki's "Perft Results" (<https://www.chessprogramming.org/Perft_Results>, CC BY-SA 3.0), each with its published count at depth 1: its number of legal moves.
const PERFT_RESULTS: [(&str, &str, usize); 7] = [
    (
        "initial position",
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        20,
    ),
    (
        "position 2, Kiwipete",
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq -",
        48,
    ),
    ("position 3", "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1", 14),
    (
        "position 4",
        "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
        6,
    ),
    (
        "position 4 mirrored",
        "r2q1rk1/pP1p2pp/Q4n2/bbp1p3/Np6/1B3NBn/pPPP1PPP/R3K2R b KQ - 0 1",
        6,
    ),
    (
        "position 5",
        "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
        44,
    ),
    (
        "position 6",
        "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
        46,
    ),
];

#[test]
fn the_published_positions_have_their_published_number_of_moves() {
    for (name, fen, count) in PERFT_RESULTS {
        let position = Position::from_fen_lenient(fen).unwrap();
        assert_eq!(position.legal_moves().len(), count, "{name}: {fen}");
    }
}

/// Nenad Petrović's position of 1964, the most legal moves known for a position reachable in a game: 218 (Chess Programming Wiki, "Chess Position", <https://www.chessprogramming.org/Chess_Position>).
#[test]
fn the_position_with_the_most_known_moves_has_218() {
    let position = Position::from_fen("R6R/3Q4/1Q4Q1/4Q3/2Q4Q/Q4Q2/pp1Q4/kBNN1KB1 w - - 0 1").unwrap();
    assert_eq!(position.legal_moves().len(), 218);
}
