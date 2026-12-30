//! The dispatcher and the slicer over the bundled PGN fixture.

use std::num::NonZeroUsize;
use std::sync::Mutex;

use luigi::dispatcher::{self, DispatchOptions};

const FIXTURE: &[u8] = include_bytes!("fixtures/sample.pgn");

/// The fixture is hand-crafted to carry exactly these 10 games — keep
/// this in sync with `tests/fixtures/sample.pgn` if either changes.
const EXPECTED_GAME_COUNT: usize = 10;

#[test]
fn dispatcher_yields_every_fixture_game() {
    let collected = Mutex::new(Vec::<Vec<u8>>::new());
    dispatcher::dispatch(FIXTURE, DispatchOptions::default(), |game| {
        collected.lock().unwrap().push(game.to_vec());
    });
    let games = collected.into_inner().unwrap();
    assert_eq!(games.len(), EXPECTED_GAME_COUNT);

    for game in &games {
        assert!(game.starts_with(b"[Event "), "{}", game.escape_ascii());
    }
}

#[test]
fn dispatcher_with_tiny_chunks_still_yields_every_game() {
    let options = DispatchOptions::default()
        .with_chunk_bytes(NonZeroUsize::new(128).unwrap())
        .with_threads(NonZeroUsize::new(4).unwrap());
    let collected = Mutex::new(Vec::<Vec<u8>>::new());
    dispatcher::dispatch(FIXTURE, options, |game| collected.lock().unwrap().push(game.to_vec()));
    let games = collected.into_inner().unwrap();
    assert_eq!(games.len(), EXPECTED_GAME_COUNT);
}

#[test]
fn fixture_contains_known_player_spellings() {
    let collected = Mutex::new(String::new());
    dispatcher::dispatch(FIXTURE, DispatchOptions::default(), |game| {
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
    let collected = Mutex::new(String::new());
    dispatcher::dispatch(FIXTURE, DispatchOptions::default(), |game| {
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
