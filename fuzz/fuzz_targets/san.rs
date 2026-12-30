//! Fuzzes the SAN reader and writer (`just fuzz san`): each input is a FEN, a line feed, then the move read in its position, the starting one when the FEN is refused, and held to the properties the seeded tests check (`crates/lucena/tests/properties/san.rs`). A finding is fixed under a failing test.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lucena::Position;

#[path = "../../crates/lucena/tests/properties/san.rs"]
mod san;

fuzz_target!(|input: &[u8]| {
    let line_feed = input.iter().position(|byte| *byte == b'\n');
    let (fen, text) = line_feed.map_or((&b""[..], input), |index| (&input[..index], &input[index + 1..]));
    let position = core::str::from_utf8(fen)
        .ok()
        .and_then(|fen| Position::from_fen_lenient(fen).ok())
        .unwrap_or_else(Position::starting);
    san::check(text, &position);
});
