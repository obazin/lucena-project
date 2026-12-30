//! Fuzzes the EPD reader and writer (`just fuzz epd`): each input is read strictly and leniently, and held to the properties the seeded tests check (`crates/lucena/tests/properties/epd.rs`). A finding is fixed under a failing test.

#![no_main]

use libfuzzer_sys::fuzz_target;

#[path = "../../crates/lucena/tests/properties/epd.rs"]
mod epd;

fuzz_target!(|text: &str| {
    epd::check(text);
});
