//! Integration test: dispatcher + slicer over the bundled PGN fixture.
//! Exercises the end-to-end byte path that phase-1 of the import will
//! use against an mmap'd source — minus the mmap itself, which lives
//! in the consumer.

use luigi::dispatcher;
use std::sync::Mutex;

const FIXTURE: &[u8] = include_bytes!("fixtures/sample.pgn");

/// The fixture is hand-crafted to carry exactly these 10 games — keep
/// this in sync with `tests/fixtures/sample.pgn` if either changes.
const EXPECTED_GAME_COUNT: usize = 10;

#[test]
fn dispatcher_yields_every_fixture_game() {
    let collected = Mutex::new(Vec::<Vec<u8>>::new());
    dispatcher::dispatch(FIXTURE, &dispatcher::DispatchConfig::default(), |game| {
        collected.lock().unwrap().push(game.to_vec());
    });
    let games = collected.into_inner().unwrap();
    assert_eq!(games.len(), EXPECTED_GAME_COUNT);

    // Every emitted game must start with [Event — slicer's boundary
    // contract held end-to-end.
    for (i, g) in games.iter().enumerate() {
        assert!(g.starts_with(b"[Event "), "game {i} doesn't start with [Event");
    }
}

#[test]
fn dispatcher_with_tiny_chunks_still_yields_every_game() {
    // 128-byte chunk cap forces the chunker into a tight loop with
    // many splits — proves the boundary discipline holds even under
    // adversarial chunking.
    let collected = Mutex::new(Vec::<Vec<u8>>::new());
    dispatcher::dispatch(
        FIXTURE,
        &dispatcher::DispatchConfig {
            chunk_bytes: 128,
            threads: 4,
        },
        |game| collected.lock().unwrap().push(game.to_vec()),
    );
    let games = collected.into_inner().unwrap();
    assert_eq!(games.len(), EXPECTED_GAME_COUNT);
}

#[test]
fn fixture_contains_known_player_spellings() {
    // The fixture deliberately seeds 3 spellings of Carlsen / Nakamura
    // to exercise players_spellings dedup in Phase C. Confirm they all
    // make it through the dispatcher (i.e. they're real, valid PGN
    // games, not silently dropped).
    let collected = Mutex::new(String::new());
    dispatcher::dispatch(FIXTURE, &dispatcher::DispatchConfig::default(), |game| {
        collected
            .lock()
            .unwrap()
            .push_str(std::str::from_utf8(game).unwrap_or(""));
    });
    let all = collected.into_inner().unwrap();
    for spelling in &["Carlsen, M", "Carlsen, Magnus", "Carlsen,M."] {
        assert!(all.contains(spelling), "fixture must include spelling: {spelling}");
    }
}

#[test]
fn fixture_contains_a_game_with_variations_and_comments() {
    // Phase 2's enrichment visitor must skip variations (Skip(true)
    // from begin_variation) but the raw byte slice preserves them.
    // Confirm the fixture has one.
    let collected = Mutex::new(String::new());
    dispatcher::dispatch(FIXTURE, &dispatcher::DispatchConfig::default(), |game| {
        collected
            .lock()
            .unwrap()
            .push_str(std::str::from_utf8(game).unwrap_or(""));
    });
    let all = collected.into_inner().unwrap();
    assert!(all.contains("(2. f4"), "fixture must contain at least one variation");
    assert!(
        all.contains("{The King's Gambit"),
        "fixture must contain at least one comment"
    );
}
