//! Tools around PGN files, built on `edwards`, the PGN reader.
//!
//! `edwards` reads the games of a byte slice and calls a visitor. A program that imports PGN files writes the same things around it: opening a file whatever its encoding, cutting megabytes into games, spreading the work across threads, and collecting what it stores of each game. This crate holds them.
//!
//! - [`PgnFile`]: a PGN file opened as UTF-8, whatever its encoding, mapped into memory when it is UTF-8 already. The only I/O in the crate.
//! - [`slicer`]: one `&[u8]` per game from a chunk aligned at `[Event ` markers.
//! - [`dispatcher`]: the chunks of one `&[u8]` handed to worker threads.
//! - [`extract_tags_in_game`] and [`extract_tags_in_games`]: the raw `(name, value)` tag pairs of each game ([`GameTags`]).
//! - [`moves_text`]: the movetext of a game's slice.
//! - [`iter_simplified_game_batches`]: one `Vec<`[`SimplifiedGame`]`>` per chunk, its tags and raw movetext, a natural unit for a program that stores games in transactions; [`import_simplified_games_from_pgn`] does it from a path.
//! - [`error`]: the error type.
//!
//! Outputs are plain structs: the crate stores nothing. A program that wants another shape of concurrency composes the slicer and the extractors itself.

mod pgn_file;
mod simplified_game_parser;
mod tags;
mod text_encoding;

pub mod dispatcher;
pub mod error;
pub mod moves_text;
pub mod slicer;

use std::io;
use std::path::Path;

pub use error::Error;
pub use pgn_file::PgnFile;
pub use simplified_game_parser::{SimplifiedGame, SimplifiedGameBatchIter, iter_simplified_game_batches};
pub use tags::{ExtractedTags, GameTags, extract_tags_in_game, extract_tags_in_games};

use dispatcher::DispatchConfig;

/// Path-based convenience wrapper: open the PGN file at `pgn` as UTF-8,
/// whatever its encoding, and return the [`SimplifiedGameBatchIter`] over
/// its games.
///
/// `chunk_size` overrides [`DispatchConfig::chunk_bytes`] (in bytes);
/// `threads_number` overrides [`DispatchConfig::threads`]. Either left
/// as `None` falls back to the dispatcher's default (4 MB chunks /
/// `min(available_parallelism, 8)` threads).
///
/// The only failure modes are opening or mmap'ing the file; tokeniser
/// errors per game are handled internally and silently skip the
/// offending game, matching [`iter_simplified_game_batches`].
///
/// The file is read once, to check its encoding, before this returns.
///
/// Consumers that need to choose their own I/O strategy (owned bytes,
/// a shared `Arc`, a non-mmap source) should call
/// [`iter_simplified_game_batches`] directly.
///
/// # Errors
///
/// When the file cannot be opened or mapped.
pub fn import_simplified_games_from_pgn(
    pgn: impl AsRef<Path>,
    chunk_size: Option<usize>,
    threads_number: Option<usize>,
) -> io::Result<SimplifiedGameBatchIter> {
    let file = PgnFile::open(pgn)?;

    let mut cfg = DispatchConfig::default();
    if let Some(c) = chunk_size {
        cfg.chunk_bytes = c;
    }
    if let Some(t) = threads_number {
        cfg.threads = t;
    }

    Ok(iter_simplified_game_batches(file, cfg))
}

/// The examples of `luigi/README.md`, run as doc tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExamples;
