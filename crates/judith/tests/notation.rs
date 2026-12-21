//! Notation across the crate: every legal move of the Chess Programming Wiki's six perft positions, and of two with Black to move, written, read back and converted to itself.

use std::collections::HashSet;

use judith::{Position, San, Uci};

/// The six positions of the Chess Programming Wiki's "Perft Results", which together hold every kind of move, then its position 4 mirrored and its position 2 with Black to move, for Black's castlings, promotions and en passant captures.
const POSITIONS: [&str; 8] = [
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
    "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
    "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
    "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
    "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
    "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
    "r2q1rk1/pP1p2pp/Q4n2/bbp1p3/Np6/1B3NBn/pPPP1PPP/R3K2R b KQ - 0 1",
    "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R b KQkq - 0 1",
];

#[test]
fn every_legal_move_written_in_uci_converts_back_to_itself() {
    for fen in POSITIONS {
        let position = Position::from_fen(fen).unwrap();
        let moves = position.legal_moves();
        for chess_move in &moves {
            let text = Uci::from_move(chess_move).to_string();
            let read = Uci::parse(&text).unwrap();
            assert_eq!(read.to_move(&position), Ok(chess_move), "{text} at {fen}");
        }
    }
}

#[test]
fn every_legal_move_written_in_san_reads_back_equal_and_apart_from_the_others() {
    for fen in POSITIONS {
        let position = Position::from_fen(fen).unwrap();
        let moves = position.legal_moves();
        let mut texts = HashSet::new();
        for chess_move in &moves {
            let san = San::from_move(&position, chess_move);
            let text = san.to_string();
            assert_eq!(San::parse(&text), Ok(san), "{text} at {fen}");
            assert!(texts.insert(text.clone()), "{text} names two moves at {fen}");
        }
    }
}

#[test]
fn every_legal_move_written_in_san_converts_back_to_itself() {
    for fen in POSITIONS {
        let position = Position::from_fen(fen).unwrap();
        let moves = position.legal_moves();
        for chess_move in &moves {
            let san = San::from_move(&position, chess_move);
            assert_eq!(san.to_move(&position), Ok(chess_move), "{san} at {fen}");
            assert_eq!(san.to_move_lenient(&position), Ok(chess_move), "{san} at {fen}");
        }
    }
}
