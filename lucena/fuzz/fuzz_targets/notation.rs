//! Fuzzes lucena's notations (`just fuzz notation`): each input is read as a FEN, an EPD, a SAN and a UCI move, to the letter and leniently. What is read to the letter is written back as it was, but for the leading zeros of a counter, what is read leniently is written in the standard's form, and every legal move of a position read is played and written; a panic, a hang or a text that does not read back is a finding, fixed under a failing test.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lucena::{Epd, Position, San, Setup, Uci};

/// Every legal move of `position` played, and written as SAN and UCI that read back to it.
fn check_moves(position: &Position) {
    for chess_move in position.legal_moves().iter() {
        let next = position.play_unchecked(chess_move);
        assert_eq!(Position::from_fen(&next.fen().to_string()), Ok(next));
        assert_eq!(San::from_move(position, chess_move).to_move(position), Ok(chess_move));
        assert_eq!(Uci::from_move(chess_move).to_move(position), Ok(chess_move));
    }
}

/// `fen` with its two counters written without leading zeros, which are read and not written back (decision 0002).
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

fn check_fen(text: &str) {
    if let Ok(setup) = Setup::from_fen(text) {
        assert_eq!(setup.fen().to_string(), without_leading_zeros(text));
        assert_eq!(Setup::from_fen_lenient(text), Ok(setup));
    }
    if let Ok(setup) = Setup::from_fen_lenient(text) {
        assert_eq!(Setup::from_fen(&setup.fen().to_string()), Ok(setup));
    }
    for position in [Position::from_fen(text), Position::from_fen_lenient(text)]
        .into_iter()
        .flatten()
    {
        assert_eq!(Position::from_fen(&position.fen().to_string()), Ok(position));
        check_moves(&position);
    }
}

fn check_epd(text: &str) {
    if let Ok(epd) = Epd::parse(text) {
        assert_eq!(epd.to_string(), text);
    }
    if let Ok(epd) = Epd::parse_lenient(text) {
        assert!(Epd::parse_lenient(&epd.to_string()).is_ok(), "{epd}");
    }
}

fn check_moves_as_text(input: &[u8]) {
    if let Ok(san) = San::parse_bytes(input) {
        assert_eq!(san.to_string().as_bytes(), input);
        assert_eq!(San::parse_bytes_lenient(input), Ok(san));
    }
    if let Ok(san) = San::parse_bytes_lenient(input) {
        assert_eq!(San::parse(&san.to_string()), Ok(san));
    }
    if let Ok(uci) = Uci::parse_bytes(input) {
        assert_eq!(uci.to_string().as_bytes(), input);
    }
}

fuzz_target!(|input: &[u8]| {
    check_moves_as_text(input);
    if let Ok(text) = core::str::from_utf8(input) {
        check_fen(text);
        check_epd(text);
    }
});
