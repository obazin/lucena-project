//! Legal moves, outcomes and notation compared with shakmaty's, at every position of random games (`docs/design.md`, Conformance).
//!
//! The games start from the starting position and from every position of the perft fixtures, read by both libraries from the same FEN; each move is picked among lucena's legal moves from a fixed seed and played by both, and a game runs until it is over or 300 plies. At every position both libraries must agree on the FEN, every en passant square written (decision 0002) and each library reading the other's, on the FEN and the EPD with the square only when a capture is legal (decision 0013), on the legal moves, check and the checking pieces, checkmate, stalemate, insufficient material and the legal en passant square; and for every legal move on its SAN with its suffix and without, and its UCI, each written by one library and read back to the same move by lucena. Release builds (`just perft`) play 10,000 games, debug builds 20.
//!
//! shakmaty is GPL-licensed: only its published API is used, and only here (`.claude/rules/clean-room.md`).

#![expect(
    clippy::panic,
    clippy::unwrap_used,
    reason = "the helpers of these tests fail them by panicking, as the tests themselves do"
)]

use std::ops::ControlFlow;

use lucena::{Epd, Position, Role, San, Suffix, Uci};
use shakmaty::fen::{self, Fen};
use shakmaty::san::SanPlus;
use shakmaty::uci::UciMove;
use shakmaty::zobrist::Zobrist64;
use shakmaty::{CastlingMode, Chess, EnPassantMode, Position as _};

/// The number of games: every start played in turn.
const GAMES: usize = if cfg!(debug_assertions) { 20 } else { 10_000 };

/// The longest game, in plies.
const PLIES: usize = 300;

/// A xorshift generator from a fixed seed: the games are the same at every run.
struct Generator(u64);

impl Generator {
    fn below(&mut self, bound: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % u64::try_from(bound).unwrap()).unwrap()
    }
}

/// The starting position, then the positions of both perft fixtures.
fn starts() -> Vec<Position> {
    let fixtures = [
        include_str!("fixtures/perft-chess-programming-wiki.epd"),
        include_str!("fixtures/perft-sedlak.epd"),
    ];
    let records = fixtures
        .iter()
        .flat_map(|fixture| fixture.lines())
        .filter(|line| !line.trim().is_empty());
    let mut positions = vec![Position::starting()];
    positions.extend(records.map(|line| Position::from_setup(*Epd::parse(line).unwrap().setup()).unwrap()));
    positions
}

/// lucena's SAN, UCI and FEN against shakmaty's at one position, each written by one library and read by the other: the SAN with its suffix and without, and the UCI of every legal move, and the FEN of the position.
fn compare_notation(position: &Position, reference: &Chess, coverage: &mut Coverage, context: &str) {
    let fen = position.fen().to_string();
    let reference_fen = shakmaty_fen(reference);
    let read = Position::from_fen(&reference_fen)
        .unwrap_or_else(|error| panic!("lucena cannot read shakmaty's {reference_fen}: {error}{context}"));
    assert_eq!(
        read, *position,
        "lucena's reading of shakmaty's {reference_fen}{context}"
    );
    assert_eq!(read.fen().to_string(), reference_fen, "{context}");
    assert_eq!(
        shakmaty_fen(&shakmaty_position(&fen)),
        fen,
        "shakmaty's reading of lucena's FEN{context}"
    );
    compare_legal_en_passant_texts(position, reference, context);
    let moves = position.legal_moves();
    for chess_move in &moves {
        let uci = Uci::from_move(chess_move).to_string();
        let reference_move = UciMove::from_ascii(uci.as_bytes())
            .unwrap()
            .to_move(reference)
            .unwrap_or_else(|error| panic!("shakmaty refuses {uci} at {fen}: {error}{context}"));
        let reference_uci = reference_move.to_uci(CastlingMode::Standard).to_string();
        assert_eq!(uci, reference_uci, "the UCI, lucena then shakmaty, at {fen}{context}");
        assert_eq!(
            Uci::parse(&reference_uci).unwrap().to_move(position),
            Ok(chess_move),
            "lucena's reading of shakmaty's {reference_uci} at {fen}{context}"
        );
        let san = San::from_move(position, chess_move);
        let reference_san = SanPlus::from_move(reference.clone(), reference_move).to_string();
        assert_eq!(
            san.to_string(),
            reference_san,
            "the SAN of {uci}, lucena then shakmaty, at {fen}{context}"
        );
        let bare_san = San::from_move_without_suffix(position, chess_move);
        assert_eq!(
            bare_san.to_string(),
            shakmaty::san::San::from_move(reference, reference_move).to_string(),
            "the SAN of {uci} without its suffix, lucena then shakmaty, at {fen}{context}"
        );
        assert_eq!(
            bare_san
                .with_suffix(Suffix::of(&position.play_unchecked(chess_move)))
                .to_string(),
            reference_san,
            "the SAN of {uci} and the suffix of the position after, lucena then shakmaty, at {fen}{context}"
        );
        let read_san = San::parse(&reference_san)
            .unwrap_or_else(|error| panic!("lucena cannot read shakmaty's {reference_san}: {error}{context}"));
        assert_eq!(
            read_san.to_move(position),
            Ok(chess_move),
            "lucena's reading of shakmaty's {reference_san} at {fen}{context}"
        );
        if san.role() != Some(Role::Pawn) {
            match (san.origin_file(), san.origin_rank()) {
                (Some(_), None) => coverage.file_disambiguations += 1,
                (None, Some(_)) => coverage.rank_disambiguations += 1,
                (Some(_), Some(_)) => coverage.square_disambiguations += 1,
                (None, None) => {}
            }
        }
        coverage.mate_suffixes += usize::from(san.suffix() == Some(Suffix::Checkmate));
        coverage.en_passant_sans += usize::from(chess_move.is_en_passant());
    }
}

/// lucena's FEN and EPD with the en passant square only when a capture there is legal (decision 0013) against shakmaty's.
fn compare_legal_en_passant_texts(position: &Position, reference: &Chess, context: &str) {
    assert_eq!(
        position.fen_with_legal_en_passant().to_string(),
        Fen::from_position(reference, EnPassantMode::Legal).to_string(),
        "the FEN with a legal en passant, lucena then shakmaty{context}"
    );
    assert_eq!(
        position.epd_with_legal_en_passant().to_string(),
        fen::Epd::from_position(reference, EnPassantMode::Legal).to_string(),
        "the EPD with a legal en passant, lucena then shakmaty{context}"
    );
}

/// What lucena and shakmaty must agree on, in a form both can give.
#[derive(PartialEq, Eq, Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one field per query compared, so that a failure names the query that differs"
)]
struct Answers {
    moves: Vec<String>,
    // Those of the 64 squares, each asked alone; for shakmaty, the same moves.
    moves_by_square: Vec<String>,
    // Those given one by one to a function; for shakmaty, the same moves.
    moves_given: Vec<String>,
    captures: Vec<String>,
    check: bool,
    checkers: Vec<u8>,
    checkmate: bool,
    stalemate: bool,
    insufficient_material: bool,
    legal_en_passant_square: Option<u8>,
    zobrist: u64,
}

fn lucena_answers(position: &Position) -> Answers {
    let mut moves: Vec<String> = position
        .legal_moves()
        .iter()
        .map(|chess_move| Uci::from_move(chess_move).to_string())
        .collect();
    moves.sort();
    let mut moves_by_square: Vec<String> = lucena::Square::ALL
        .into_iter()
        .flat_map(|origin| position.legal_moves_from(origin))
        .map(|chess_move| Uci::from_move(chess_move).to_string())
        .collect();
    moves_by_square.sort();
    let mut moves_given: Vec<String> = Vec::new();
    let answer = position.try_for_each_legal_move(|chess_move| {
        moves_given.push(Uci::from_move(chess_move).to_string());
        ControlFlow::<()>::Continue(())
    });
    assert!(answer.is_continue());
    moves_given.sort();
    let mut captures: Vec<String> = position
        .legal_captures()
        .iter()
        .map(|chess_move| Uci::from_move(chess_move).to_string())
        .collect();
    captures.sort();
    Answers {
        moves,
        moves_by_square,
        moves_given,
        captures,
        check: position.is_check(),
        checkers: position.checkers().into_iter().map(lucena::Square::index).collect(),
        checkmate: position.is_checkmate(),
        stalemate: position.is_stalemate(),
        insufficient_material: position.is_insufficient_material(),
        legal_en_passant_square: position.legal_en_passant_square().map(lucena::Square::index),
        zobrist: position.zobrist().value(),
    }
}

/// shakmaty's position from a FEN lucena wrote.
fn shakmaty_position(fen: &str) -> Chess {
    Fen::from_ascii(fen.as_bytes())
        .unwrap_or_else(|error| panic!("shakmaty cannot read {fen}: {error}"))
        .into_position(CastlingMode::Standard)
        .unwrap_or_else(|error| panic!("shakmaty refuses {fen}: {error}"))
}

/// shakmaty's FEN, every en passant square written, as lucena writes it (decision 0002).
fn shakmaty_fen(position: &Chess) -> String {
    Fen::from_position(position, EnPassantMode::Always).to_string()
}

fn shakmaty_answers(position: &Chess) -> Answers {
    let mut moves: Vec<String> = position
        .legal_moves()
        .iter()
        .map(|chess_move| chess_move.to_uci(CastlingMode::Standard).to_string())
        .collect();
    moves.sort();
    let mut captures: Vec<String> = position
        .capture_moves()
        .iter()
        .map(|chess_move| chess_move.to_uci(CastlingMode::Standard).to_string())
        .collect();
    captures.sort();
    Answers {
        moves_by_square: moves.clone(),
        moves_given: moves.clone(),
        moves,
        captures,
        check: position.is_check(),
        checkers: position.checkers().into_iter().map(|square| square as u8).collect(),
        checkmate: position.is_checkmate(),
        stalemate: position.is_stalemate(),
        insufficient_material: position.is_insufficient_material(),
        legal_en_passant_square: position.ep_square(EnPassantMode::Legal).map(|square| square as u8),
        zobrist: shakmaty_zobrist(position),
    }
}

/// shakmaty's 64-bit Zobrist hash on the PolyGlot table, the en passant file counted only when the capture is legal, as lucena counts it (decision 0009).
fn shakmaty_zobrist(position: &Chess) -> u64 {
    position.zobrist_hash::<Zobrist64>(EnPassantMode::Legal).0
}

/// What the games went through, so that a generator drifting into dull games fails.
#[derive(Default, Debug)]
struct Coverage {
    positions: usize,
    castlings: usize,
    en_passant_captures: usize,
    promotions: usize,
    checkmates: usize,
    stalemates: usize,
    insufficient_material: usize,
    file_disambiguations: usize,
    rank_disambiguations: usize,
    square_disambiguations: usize,
    mate_suffixes: usize,
    en_passant_sans: usize,
    en_passant_squares_without_capture: usize,
    legal_en_passant_squares: usize,
}

#[test]
fn legal_moves_and_outcomes_agree_with_shakmaty_along_random_games() {
    let starts = starts();
    let mut generator = Generator(0x5DA3_7E0F_0000_0014);
    let mut coverage = Coverage::default();
    for game in 0..GAMES {
        let start = starts[game % starts.len()];
        let mut position = start;
        let mut reference = shakmaty_position(&start.fen().to_string());
        let mut played = Vec::new();
        for _ in 0..=PLIES {
            let fen = position.fen().to_string();
            assert_eq!(
                fen,
                shakmaty_fen(&reference),
                "the FEN of lucena, then of shakmaty, reached from {} by {}",
                start.fen(),
                played.join(" ")
            );
            let lucena = lucena_answers(&position);
            let shakmaty = shakmaty_answers(&reference);
            assert_eq!(
                lucena,
                shakmaty,
                "lucena, then shakmaty, at {fen}\nreached from {} by {}",
                start.fen(),
                played.join(" ")
            );
            compare_notation(
                &position,
                &reference,
                &mut coverage,
                &format!("\nreached from {} by {}", start.fen(), played.join(" ")),
            );
            coverage.positions += 1;
            if position.en_passant_square().is_some() {
                if lucena.legal_en_passant_square.is_some() {
                    coverage.legal_en_passant_squares += 1;
                } else {
                    coverage.en_passant_squares_without_capture += 1;
                }
            }
            coverage.checkmates += usize::from(lucena.checkmate);
            coverage.stalemates += usize::from(lucena.stalemate);
            coverage.insufficient_material += usize::from(lucena.insufficient_material);
            let moves = position.legal_moves();
            if moves.is_empty() || position.outcome().is_some() || played.len() == PLIES {
                break;
            }
            let chosen = moves.get(generator.below(moves.len())).unwrap();
            coverage.castlings += usize::from(chosen.is_castling());
            coverage.en_passant_captures += usize::from(chosen.is_en_passant());
            coverage.promotions += usize::from(chosen.is_promotion());
            let notation = Uci::from_move(chosen).to_string();
            let reference_move = UciMove::from_ascii(notation.as_bytes())
                .unwrap()
                .to_move(&reference)
                .unwrap();
            reference.play_unchecked(reference_move);
            played.push(notation);
            position = position.play(chosen).unwrap();
        }
    }
    if !cfg!(debug_assertions) {
        assert!(
            coverage.castlings >= 250
                && coverage.en_passant_captures >= 50
                && coverage.promotions >= 5_000
                && coverage.checkmates >= 250
                && coverage.stalemates >= 250
                && coverage.insufficient_material >= 3_000
                && coverage.file_disambiguations >= 1
                && coverage.rank_disambiguations >= 1
                && coverage.square_disambiguations >= 1
                && coverage.mate_suffixes >= 1
                && coverage.en_passant_sans >= 1
                && coverage.en_passant_squares_without_capture >= 1
                && coverage.legal_en_passant_squares >= 1,
            "{coverage:?}"
        );
    }
}

/// Positions where an en passant square and a legal capture part ways, each with itself less its en passant square and whether the capture is legal: a capture pinned along the rank or on a diagonal, one that takes the checking pawn, and a square with no pawn beside.
const EN_PASSANT_POSITIONS: [(&str, &str, bool); 4] = [
    (
        "8/8/8/KPp4r/8/8/8/4k3 w - c6 0 2",
        "8/8/8/KPp4r/8/8/8/4k3 w - - 0 2",
        false,
    ),
    (
        "4k3/5b2/8/2pP4/8/8/K7/8 w - c6 0 2",
        "4k3/5b2/8/2pP4/8/8/K7/8 w - - 0 2",
        false,
    ),
    (
        "8/8/8/2k5/3Pp3/8/8/4K3 b - d3 0 1",
        "8/8/8/2k5/3Pp3/8/8/4K3 b - - 0 1",
        true,
    ),
    (
        "4k3/8/8/3p4/8/8/8/4K3 w - d6 0 1",
        "4k3/8/8/3p4/8/8/8/4K3 w - - 0 1",
        false,
    ),
];

/// Each hand-built en passant position is hashed by lucena and by shakmaty, and by lucena without its en passant square.
#[test]
fn the_hash_of_hand_built_en_passant_positions_agrees_with_shakmaty() {
    for (fen, without, legal) in EN_PASSANT_POSITIONS {
        let position = Position::from_fen(fen).unwrap();
        assert_eq!(position.legal_en_passant_square().is_some(), legal, "{fen}");
        assert_eq!(
            position.zobrist().value(),
            shakmaty_zobrist(&shakmaty_position(fen)),
            "{fen}"
        );
        let hash_without = Position::from_fen(without).unwrap().zobrist();
        assert_eq!(position.zobrist() == hash_without, !legal, "{fen}");
    }
}

/// Each hand-built en passant position is written with its square only when the capture is legal, as shakmaty writes it, and otherwise as the position without the square.
#[test]
fn the_texts_of_hand_built_en_passant_positions_agree_with_shakmaty() {
    for (fen, without, legal) in EN_PASSANT_POSITIONS {
        let position = Position::from_fen(fen).unwrap();
        compare_legal_en_passant_texts(&position, &shakmaty_position(fen), &format!(" at {fen}"));
        let expected = if legal { fen } else { without };
        assert_eq!(position.fen_with_legal_en_passant().to_string(), expected);
    }
}
