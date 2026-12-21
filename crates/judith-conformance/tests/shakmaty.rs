//! Legal moves and outcomes compared with shakmaty's, at every position of random games (`docs/design.md`, Conformance).
//!
//! The games start from the starting position and from every position of the perft fixtures, read by both libraries from the same FEN; each move is picked among judith's legal moves from a fixed seed and played by both, and a game runs until it is over or 300 plies. At every position both libraries must agree on the FEN, every en passant square written (decision 0002), on the legal moves, check and the checking pieces, checkmate, stalemate, insufficient material and the legal en passant square. Release builds (`just perft`) play 10,000 games, debug builds 20.
//!
//! shakmaty is GPL-licensed: only its published API is used, and only here (`.claude/rules/clean-room.md`).

#![expect(
    clippy::panic,
    clippy::unwrap_used,
    reason = "the helpers of these tests fail them by panicking, as the tests themselves do"
)]

use judith::{Epd, Move, Position, Role};
use shakmaty::fen::Fen;
use shakmaty::uci::UciMove;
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

/// A move in UCI notation, castling as the king's move of two squares.
fn uci(chess_move: Move) -> String {
    let promotion = match chess_move.promotion() {
        Some(Role::Queen) => "q",
        Some(Role::Rook) => "r",
        Some(Role::Bishop) => "b",
        Some(Role::Knight) => "n",
        Some(role @ (Role::Pawn | Role::King)) => panic!("a promotion to {role:?}"),
        None => "",
    };
    format!("{}{}{promotion}", chess_move.origin(), chess_move.destination())
}

/// What judith and shakmaty must agree on, in a form both can give.
#[derive(PartialEq, Eq, Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one field per query compared, so that a failure names the query that differs"
)]
struct Answers {
    moves: Vec<String>,
    check: bool,
    checkers: Vec<u8>,
    checkmate: bool,
    stalemate: bool,
    insufficient_material: bool,
    legal_en_passant_square: Option<u8>,
}

fn judith_answers(position: &Position) -> Answers {
    let mut moves: Vec<String> = position
        .legal_moves()
        .iter()
        .map(|chess_move| uci(*chess_move))
        .collect();
    moves.sort();
    Answers {
        moves,
        check: position.is_check(),
        checkers: position.checkers().into_iter().map(judith::Square::index).collect(),
        checkmate: position.is_checkmate(),
        stalemate: position.is_stalemate(),
        insufficient_material: position.is_insufficient_material(),
        legal_en_passant_square: position.legal_en_passant_square().map(judith::Square::index),
    }
}

/// shakmaty's position from a FEN judith wrote.
fn shakmaty_position(fen: &str) -> Chess {
    Fen::from_ascii(fen.as_bytes())
        .unwrap_or_else(|error| panic!("shakmaty cannot read {fen}: {error}"))
        .into_position(CastlingMode::Standard)
        .unwrap_or_else(|error| panic!("shakmaty refuses {fen}: {error}"))
}

/// shakmaty's FEN, every en passant square written, as judith writes it (decision 0002).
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
    Answers {
        moves,
        check: position.is_check(),
        checkers: position.checkers().into_iter().map(|square| square as u8).collect(),
        checkmate: position.is_checkmate(),
        stalemate: position.is_stalemate(),
        insufficient_material: position.is_insufficient_material(),
        legal_en_passant_square: position.ep_square(EnPassantMode::Legal).map(|square| square as u8),
    }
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
                "the FEN of judith, then of shakmaty, reached from {} by {}",
                start.fen(),
                played.join(" ")
            );
            let judith = judith_answers(&position);
            let shakmaty = shakmaty_answers(&reference);
            assert_eq!(
                judith,
                shakmaty,
                "judith, then shakmaty, at {fen}\nreached from {} by {}",
                start.fen(),
                played.join(" ")
            );
            coverage.positions += 1;
            coverage.checkmates += usize::from(judith.checkmate);
            coverage.stalemates += usize::from(judith.stalemate);
            coverage.insufficient_material += usize::from(judith.insufficient_material);
            let moves = position.legal_moves();
            if moves.is_empty() || position.outcome().is_some() || played.len() == PLIES {
                break;
            }
            let chosen = moves[generator.below(moves.len())];
            coverage.castlings += usize::from(chosen.is_castling());
            coverage.en_passant_captures += usize::from(chosen.is_en_passant());
            coverage.promotions += usize::from(chosen.is_promotion());
            let notation = uci(chosen);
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
                && coverage.insufficient_material >= 3_000,
            "{coverage:?}"
        );
    }
}
