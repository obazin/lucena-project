//! Fuzzes luigi's import (`just fuzz import`): each input is a file, opened as UTF-8 whatever its encoding, then cut into games. A text that is not UTF-8, a panic, or games that depend on the size of a chunk or on the number of threads is a finding, fixed under a failing test and kept among luigi's tests.

#![no_main]

use std::cell::RefCell;
use std::fs::File;
use std::io::{Seek, Write};
use std::num::NonZeroUsize;

use libfuzzer_sys::fuzz_target;
use luigi::dispatcher::DispatchOptions;
use luigi::slicer::PerGameSlices;
use luigi::{PgnFile, SimplifiedGame, extract_tags_in_games, simplified_game_batches};

thread_local! {
    /// The file each input is written to, without a name: it goes with the process.
    static FILE: RefCell<File> = RefCell::new(tempfile::tempfile().expect("a temporary file"));
}

/// `input` as a file opened by luigi.
fn open(input: &[u8]) -> PgnFile {
    FILE.with_borrow_mut(|file| {
        file.set_len(0)
            .and_then(|()| file.rewind())
            .and_then(|()| file.write_all(input))
            .and_then(|()| PgnFile::from_file(file))
            .expect("the temporary file is written and read")
    })
}

/// The games of `text`, sorted, and how many are left out.
fn import(text: &[u8], chunk_bytes: usize, threads: usize) -> (Vec<SimplifiedGame>, usize) {
    let number = |value| NonZeroUsize::new(value).expect("not zero");
    let options = DispatchOptions::default()
        .with_chunk_bytes(number(chunk_bytes))
        .with_threads(number(threads));
    let mut games = Vec::new();
    let mut skipped = 0;
    for batch in simplified_game_batches(text.to_vec(), options) {
        skipped += batch.skipped();
        games.extend(batch);
    }
    games.sort_by(|left, right| parts(left).cmp(&parts(right)));
    (games, skipped)
}

/// The tags and the movetext of `game`.
fn parts(game: &SimplifiedGame) -> (&[(Vec<u8>, Vec<u8>)], &[u8]) {
    (game.tags().pairs(), game.movetext())
}

fuzz_target!(|input: &[u8]| {
    let file = open(input);
    let text = file.as_bytes();
    assert!(std::str::from_utf8(text).is_ok(), "the text is not UTF-8");

    let slices: Vec<&[u8]> = PerGameSlices::new(text).collect();
    assert!(slices.iter().all(|slice| !slice.is_empty()), "an empty game");
    assert!(text.ends_with(&slices.concat()), "bytes lost between two games");

    let (games, skipped) = import(text, 1 << 20, 1);
    assert_eq!(games.len() + skipped, slices.len());
    let refused = extract_tags_in_games(text).filter(Result::is_err).count();
    assert_eq!(refused, skipped);
    for (chunk_bytes, threads) in [(1, 1), (64, 2)] {
        let (others, other_skipped) = import(text, chunk_bytes, threads);
        assert_eq!(skipped, other_skipped);
        assert!(others.iter().map(parts).eq(games.iter().map(parts)), "other games");
    }
});
