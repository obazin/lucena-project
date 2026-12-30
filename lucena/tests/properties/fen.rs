//! What holds of any text read as a FEN: no panic, and what is read is written back to a text that reads the same.

use lucena::{Move, Position, San, Setup, Uci};

/// `fen` with its two counters written without leading zeros, which are read and not written back (`lucena/docs/decisions/0002-fen-and-epd-follow-the-pgn-standard.md`).
fn without_leading_zeros(fen: &str) -> String {
    let fields = fen.split(' ').enumerate().map(|(index, field)| match index {
        4 | 5 => match field.trim_start_matches('0') {
            "" => "0",
            digits => digits,
        },
        _ => field,
    });
    fields.collect::<Vec<_>>().join(" ")
}

/// Checks `text` as a FEN, strictly and leniently, as a setup and as a position; the number of readings that accept it.
pub(crate) fn check(text: &str) -> usize {
    let strict = Setup::from_fen(text);
    let lenient = Setup::from_fen_lenient(text);
    if let Ok(setup) = strict {
        assert_eq!(setup.fen().to_string(), without_leading_zeros(text));
        assert_eq!(lenient, Ok(setup), "{text:?} read strictly and not leniently");
    }
    let mut accepted = 0;
    for setup in [strict, lenient].into_iter().flatten() {
        accepted += 1;
        assert_eq!(Setup::from_fen(&setup.fen().to_string()), Ok(setup), "{text:?}");
    }
    for position in [Position::from_fen(text), Position::from_fen_lenient(text)]
        .into_iter()
        .flatten()
    {
        accepted += 1;
        check_position(&position);
    }
    accepted
}

/// `position` reads back from the FEN it writes, and from the one with a legal en passant square to a position with the same moves and hash; so does each position a legal move leads to, and each legal move from its SAN and its UCI.
fn check_position(position: &Position) {
    assert_eq!(Position::from_fen(&position.fen().to_string()), Ok(*position));
    let text = position.fen_with_legal_en_passant().to_string();
    assert_eq!(
        Position::from_fen(&text).map(|read| (moves(&read), read.zobrist())),
        Ok((moves(position), position.zobrist())),
        "{text}"
    );
    for chess_move in &position.legal_moves() {
        let next = position.play_unchecked(chess_move);
        assert_eq!(Position::from_fen(&next.fen().to_string()), Ok(next));
        assert_eq!(
            San::from_move(position, chess_move).to_move(position),
            Ok(chess_move),
            "{text}"
        );
        assert_eq!(Uci::from_move(chess_move).to_move(position), Ok(chess_move), "{text}");
    }
}

fn moves(position: &Position) -> Vec<Move> {
    position.legal_moves().iter().collect()
}
