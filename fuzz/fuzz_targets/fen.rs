//! Fuzzes the FEN reader and writer (`just fuzz fen`): each input is read strictly and leniently, and held to the properties the seeded tests check (`crates/lucena/tests/properties/fen.rs`). A finding is fixed under a failing test.

#![no_main]

use libfuzzer_sys::fuzz_target;

#[path = "../../crates/lucena/tests/properties/fen.rs"]
mod fen;

fuzz_target!(|text: &str| {
    fen::check(text);
});
