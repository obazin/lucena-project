//! The same work on judith, shakmaty and chess, on the same machine (`docs/performance.md`): perft of the starting position at depth 5 and of the Chess Programming Wiki's position 2 at depth 4, the legal moves of the wiki's six positions, their moves played after a legality check, written as SAN, and read back from SAN and from UCI; and, on judith and shakmaty, whose hashes agree, the Zobrist hash of the six positions and every legal move played with the new position's hash taken.
//!
//! Each library is used through its own public API, each perft counting the last level in bulk by the length of the legal move list. shakmaty is GPL-licensed and used here only (`.claude/rules/clean-room.md`).

#![expect(
    clippy::panic,
    reason = "a bench given a position a library refuses stops before timing, as a test fails"
)]

use std::fmt::Write as _;
use std::hint::black_box;
use std::str::FromStr;

use chess::{Board, ChessMove, MoveGen};
use criterion::{Criterion, criterion_group, criterion_main};
use judith::{Position, San, Uci};
use shakmaty::fen::Fen;
use shakmaty::san::SanPlus;
use shakmaty::uci::UciMove;
use shakmaty::zobrist::Zobrist64;
use shakmaty::{CastlingMode, Chess, EnPassantMode, Position as _};

/// The Chess Programming Wiki's six perft positions.
const POSITIONS: [&str; 6] = [
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
    "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
    "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
    "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
    "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
    "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
];

/// The perfts compared, with their published counts (Chess Programming Wiki, "Perft Results"), checked before timing.
const PERFTS: [(&str, &str, u32, u64); 2] = [
    ("start-5", POSITIONS[0], 5, 4_865_609),
    ("kiwipete-4", POSITIONS[1], 4, 4_085_603),
];

fn judith_position(fen: &str) -> Position {
    Position::from_fen(fen).unwrap_or_else(|error| panic!("judith refuses {fen}: {error}"))
}

fn shakmaty_position(fen: &str) -> Chess {
    Fen::from_ascii(fen.as_bytes())
        .unwrap_or_else(|error| panic!("shakmaty cannot read {fen}: {error}"))
        .into_position(CastlingMode::Standard)
        .unwrap_or_else(|error| panic!("shakmaty refuses {fen}: {error}"))
}

fn chess_board(fen: &str) -> Board {
    Board::from_str(fen).unwrap_or_else(|error| panic!("chess refuses {fen}: {error}"))
}

fn count(length: usize) -> u64 {
    u64::try_from(length).unwrap_or(u64::MAX)
}

fn judith_perft(position: &Position, depth: u32) -> u64 {
    let moves = position.legal_moves();
    if depth <= 1 {
        return count(moves.len());
    }
    moves
        .iter()
        .map(|chess_move| judith_perft(&position.play_unchecked(chess_move), depth - 1))
        .sum()
}

fn shakmaty_perft(position: &Chess, depth: u32) -> u64 {
    let moves = position.legal_moves();
    if depth <= 1 {
        return count(moves.len());
    }
    moves
        .into_iter()
        .map(|chess_move| {
            let mut next = position.clone();
            next.play_unchecked(chess_move);
            shakmaty_perft(&next, depth - 1)
        })
        .sum()
}

fn chess_perft(board: &Board, depth: u32) -> u64 {
    let moves = MoveGen::new_legal(board);
    if depth <= 1 {
        return count(moves.len());
    }
    moves
        .map(|chess_move| chess_perft(&board.make_move_new(chess_move), depth - 1))
        .sum()
}

fn perfts(criterion: &mut Criterion) {
    for (name, fen, depth, expected) in PERFTS {
        let mut group = criterion.benchmark_group(format!("perft/{name}"));
        group.sample_size(10);
        let judith = judith_position(fen);
        let shakmaty = shakmaty_position(fen);
        let chess = chess_board(fen);
        assert_eq!(judith_perft(&judith, depth), expected, "judith, {name}");
        assert_eq!(shakmaty_perft(&shakmaty, depth), expected, "shakmaty, {name}");
        assert_eq!(chess_perft(&chess, depth), expected, "chess, {name}");
        group.bench_function("judith", |bencher| {
            bencher.iter(|| judith_perft(black_box(&judith), depth));
        });
        group.bench_function("shakmaty", |bencher| {
            bencher.iter(|| shakmaty_perft(black_box(&shakmaty), depth));
        });
        group.bench_function("chess", |bencher| {
            bencher.iter(|| chess_perft(black_box(&chess), depth));
        });
        group.finish();
    }
}

/// Every legal move of the six positions, produced in full: judith's and shakmaty's lists, and every move of chess's generator.
fn legal_moves(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("legal_moves/six-positions");
    let judith: Vec<Position> = POSITIONS.iter().map(|fen| judith_position(fen)).collect();
    let shakmaty: Vec<Chess> = POSITIONS.iter().map(|fen| shakmaty_position(fen)).collect();
    let chess: Vec<Board> = POSITIONS.iter().map(|fen| chess_board(fen)).collect();
    group.bench_function("judith", |bencher| {
        bencher.iter(|| {
            for position in black_box(&judith) {
                for chess_move in &position.legal_moves() {
                    black_box(chess_move);
                }
            }
        });
    });
    group.bench_function("shakmaty", |bencher| {
        bencher.iter(|| {
            for position in black_box(&shakmaty) {
                black_box(position.legal_moves());
            }
        });
    });
    group.bench_function("chess", |bencher| {
        bencher.iter(|| {
            for board in black_box(&chess) {
                for chess_move in MoveGen::new_legal(board) {
                    black_box(chess_move);
                }
            }
        });
    });
    group.finish();
}

/// Every legal move of the six positions played after a legality check, as a move from outside (typed, read from a file) is played.
fn play_checked(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("play_checked/six-positions");
    let judith: Vec<(Position, Vec<judith::Move>)> = POSITIONS
        .iter()
        .map(|fen| {
            let position = judith_position(fen);
            let moves = position.legal_moves().iter().collect();
            (position, moves)
        })
        .collect();
    let shakmaty: Vec<(Chess, Vec<shakmaty::Move>)> = POSITIONS
        .iter()
        .map(|fen| {
            let position = shakmaty_position(fen);
            let moves = position.legal_moves().into_iter().collect();
            (position, moves)
        })
        .collect();
    let chess: Vec<(Board, Vec<chess::ChessMove>)> = POSITIONS
        .iter()
        .map(|fen| {
            let board = chess_board(fen);
            let moves = MoveGen::new_legal(&board).collect();
            (board, moves)
        })
        .collect();
    group.bench_function("judith", |bencher| {
        bencher.iter(|| {
            for (position, moves) in black_box(&judith) {
                for chess_move in moves {
                    black_box(position.play(*chess_move)).ok();
                }
            }
        });
    });
    group.bench_function("shakmaty", |bencher| {
        bencher.iter(|| {
            for (position, moves) in black_box(&shakmaty) {
                for chess_move in moves {
                    black_box(position.clone().play(*chess_move)).ok();
                }
            }
        });
    });
    group.bench_function("chess", |bencher| {
        bencher.iter(|| {
            for (board, moves) in black_box(&chess) {
                for chess_move in moves {
                    if board.legal(*chess_move) {
                        black_box(board.make_move_new(*chess_move));
                    }
                }
            }
        });
    });
    group.finish();
}

/// Each legal move of a position as one library's move, with its SAN and its UCI.
type Notated<Position, Move> = Vec<(Position, Vec<(Move, String, String)>)>;

/// A position of each library with each legal move as that library's move, its SAN and its UCI, prepared before timing and checked to convert back to the move in each library.
struct Prepared {
    judith: Notated<Position, judith::Move>,
    shakmaty: Notated<Chess, shakmaty::Move>,
    chess: Notated<Board, ChessMove>,
}

fn prepared() -> Prepared {
    let mut prepared = Prepared {
        judith: Vec::new(),
        shakmaty: Vec::new(),
        chess: Vec::new(),
    };
    for fen in POSITIONS {
        let judith = judith_position(fen);
        let shakmaty = shakmaty_position(fen);
        let chess = chess_board(fen);
        let (mut judith_moves, mut shakmaty_moves, mut chess_moves) = (Vec::new(), Vec::new(), Vec::new());
        for chess_move in &judith.legal_moves() {
            let san = San::from_move(&judith, chess_move).to_string();
            let uci = Uci::from_move(chess_move).to_string();
            let shakmaty_move = UciMove::from_ascii(uci.as_bytes())
                .ok()
                .and_then(|read| read.to_move(&shakmaty).ok())
                .unwrap_or_else(|| panic!("shakmaty refuses {uci} at {fen}"));
            assert_eq!(
                SanPlus::from_move(shakmaty.clone(), shakmaty_move).to_string(),
                san,
                "at {fen}"
            );
            let shakmaty_san = SanPlus::from_ascii(san.as_bytes())
                .ok()
                .and_then(|read| read.san.to_move(&shakmaty).ok());
            assert_eq!(
                shakmaty_san,
                Some(shakmaty_move),
                "shakmaty's reading of {san} at {fen}"
            );
            let chess_move_of_chess =
                ChessMove::from_str(&uci).unwrap_or_else(|error| panic!("chess refuses {uci}: {error}"));
            assert!(chess.legal(chess_move_of_chess), "chess refuses {uci} at {fen}");
            // chess refuses the promotions with capture d7xc8 of position 5 (docs/performance.md); any other SAN it reads to the move.
            match ChessMove::from_san(&chess, &san) {
                Ok(read) => assert_eq!(read, chess_move_of_chess, "chess's reading of {san} at {fen}"),
                Err(_) => assert!(san.starts_with("dxc8="), "chess refuses {san} at {fen}"),
            }
            judith_moves.push((chess_move, san.clone(), uci.clone()));
            shakmaty_moves.push((shakmaty_move, san.clone(), uci.clone()));
            chess_moves.push((chess_move_of_chess, san, uci));
        }
        prepared.judith.push((judith, judith_moves));
        prepared.shakmaty.push((shakmaty, shakmaty_moves));
        prepared.chess.push((chess, chess_moves));
    }
    prepared
}

/// Every legal move of the six positions written as SAN with its suffix, into one buffer cleared before each move. chess has no SAN writer.
fn san_from_move(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("san_from_move/six-positions");
    let prepared = prepared();
    let mut text = String::with_capacity(16);
    group.bench_function("judith", |bencher| {
        bencher.iter(|| {
            for (position, moves) in black_box(&prepared.judith) {
                for (chess_move, _, _) in moves {
                    text.clear();
                    write!(text, "{}", San::from_move(position, *chess_move)).ok();
                    black_box(&text);
                }
            }
        });
    });
    group.bench_function("shakmaty", |bencher| {
        bencher.iter(|| {
            for (position, moves) in black_box(&prepared.shakmaty) {
                for (chess_move, _, _) in moves {
                    text.clear();
                    write!(text, "{}", SanPlus::from_move(position.clone(), *chess_move)).ok();
                    black_box(&text);
                }
            }
        });
    });
    group.finish();
}

/// The SAN of every legal move of the six positions, prepared before timing, read and converted to the move.
fn san_to_move(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("san_to_move/six-positions");
    let prepared = prepared();
    group.bench_function("judith", |bencher| {
        bencher.iter(|| {
            for (position, moves) in black_box(&prepared.judith) {
                for (_, san, _) in moves {
                    black_box(San::parse(san).ok().and_then(|read| read.to_move(position).ok()));
                }
            }
        });
    });
    group.bench_function("shakmaty", |bencher| {
        bencher.iter(|| {
            for (position, moves) in black_box(&prepared.shakmaty) {
                for (_, san, _) in moves {
                    black_box(
                        SanPlus::from_ascii(san.as_bytes())
                            .ok()
                            .and_then(|read| read.san.to_move(position).ok()),
                    );
                }
            }
        });
    });
    group.bench_function("chess", |bencher| {
        bencher.iter(|| {
            for (board, moves) in black_box(&prepared.chess) {
                for (_, san, _) in moves {
                    black_box(ChessMove::from_san(board, san).ok());
                }
            }
        });
    });
    group.finish();
}

/// The UCI of every legal move of the six positions, prepared before timing, read and converted to a legal move.
fn uci_to_move(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("uci_to_move/six-positions");
    let prepared = prepared();
    group.bench_function("judith", |bencher| {
        bencher.iter(|| {
            for (position, moves) in black_box(&prepared.judith) {
                for (_, _, uci) in moves {
                    black_box(Uci::parse(uci).ok().and_then(|read| read.to_move(position).ok()));
                }
            }
        });
    });
    group.bench_function("shakmaty", |bencher| {
        bencher.iter(|| {
            for (position, moves) in black_box(&prepared.shakmaty) {
                for (_, _, uci) in moves {
                    black_box(
                        UciMove::from_ascii(uci.as_bytes())
                            .ok()
                            .and_then(|read| read.to_move(position).ok()),
                    );
                }
            }
        });
    });
    group.bench_function("chess", |bencher| {
        bencher.iter(|| {
            for (board, moves) in black_box(&prepared.chess) {
                for (_, _, uci) in moves {
                    black_box(ChessMove::from_str(uci).ok().filter(|read| board.legal(*read)));
                }
            }
        });
    });
    group.finish();
}

/// shakmaty's hash of a position on the PolyGlot table, the en passant file counted when the capture is legal, as judith's.
fn shakmaty_zobrist(position: &Chess) -> u64 {
    position.zobrist_hash::<Zobrist64>(EnPassantMode::Legal).0
}

/// The hash of each of the six positions, each library's way: judith reads the hash its position keeps, shakmaty computes it from the board. Checked equal before timing.
fn zobrist(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("zobrist/six-positions");
    let judith: Vec<Position> = POSITIONS.iter().map(|fen| judith_position(fen)).collect();
    let shakmaty: Vec<Chess> = POSITIONS.iter().map(|fen| shakmaty_position(fen)).collect();
    for (position, reference) in judith.iter().zip(&shakmaty) {
        assert_eq!(
            position.zobrist().value(),
            shakmaty_zobrist(reference),
            "{}",
            position.fen()
        );
    }
    group.bench_function("judith", |bencher| {
        bencher.iter(|| {
            for position in black_box(&judith) {
                black_box(position.zobrist());
            }
        });
    });
    group.bench_function("shakmaty", |bencher| {
        bencher.iter(|| {
            for position in black_box(&shakmaty) {
                black_box(position.zobrist_hash::<Zobrist64>(EnPassantMode::Legal));
            }
        });
    });
    group.finish();
}

/// shakmaty's hash after a move, its way: the hash updated from the move, or, for a move whose update it leaves to the caller (a double pawn push), the new position's hash from scratch.
fn shakmaty_zobrist_after(position: &Chess, hash: Zobrist64, chess_move: shakmaty::Move, next: &Chess) -> Zobrist64 {
    position
        .update_zobrist_hash(hash, chess_move, EnPassantMode::Legal)
        .unwrap_or_else(|| next.zobrist_hash(EnPassantMode::Legal))
}

/// Every legal move of the six positions played and the new position's hash taken, each library's way: judith plays with `play_unchecked` and reads the hash the new position keeps; shakmaty plays the move on a copy and updates the hash from the move with `update_zobrist_hash`, hashing the new position from scratch when the update gives none. Checked equal before timing.
fn play_and_zobrist(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("play_and_zobrist/six-positions");
    let judith: Vec<(Position, Vec<judith::Move>)> = POSITIONS
        .iter()
        .map(|fen| {
            let position = judith_position(fen);
            let moves = position.legal_moves().iter().collect();
            (position, moves)
        })
        .collect();
    let shakmaty: Vec<(Chess, Zobrist64, Vec<shakmaty::Move>)> = POSITIONS
        .iter()
        .map(|fen| {
            let position = shakmaty_position(fen);
            let hash = position.zobrist_hash::<Zobrist64>(EnPassantMode::Legal);
            let moves = position.legal_moves().into_iter().collect();
            (position, hash, moves)
        })
        .collect();
    for ((position, moves), (reference, hash, _)) in judith.iter().zip(&shakmaty) {
        for chess_move in moves {
            let uci = Uci::from_move(*chess_move).to_string();
            let reference_move = UciMove::from_ascii(uci.as_bytes())
                .ok()
                .and_then(|read| read.to_move(reference).ok())
                .unwrap_or_else(|| panic!("shakmaty refuses {uci}"));
            let mut next = reference.clone();
            next.play_unchecked(reference_move);
            assert_eq!(
                position.play_unchecked(*chess_move).zobrist().value(),
                shakmaty_zobrist_after(reference, *hash, reference_move, &next).0,
                "{uci} at {}",
                position.fen()
            );
        }
    }
    group.bench_function("judith", |bencher| {
        bencher.iter(|| {
            for (position, moves) in black_box(&judith) {
                for chess_move in moves {
                    let next = position.play_unchecked(*chess_move);
                    black_box((next, next.zobrist()));
                }
            }
        });
    });
    group.bench_function("shakmaty", |bencher| {
        bencher.iter(|| {
            for (position, hash, moves) in black_box(&shakmaty) {
                for chess_move in moves {
                    let mut next = position.clone();
                    next.play_unchecked(*chess_move);
                    let updated = shakmaty_zobrist_after(position, *hash, *chess_move, &next);
                    black_box((next, updated));
                }
            }
        });
    });
    group.finish();
}

criterion_group!(
    benches,
    perfts,
    legal_moves,
    play_checked,
    san_from_move,
    san_to_move,
    uci_to_move,
    zobrist,
    play_and_zobrist
);
criterion_main!(benches);
