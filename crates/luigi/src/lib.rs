//! Tools around PGN files, built on `edwards`, the PGN reader.
//!
//! `edwards` reads the games of a byte slice and calls a visitor. A program that imports PGN files writes the same things around it: opening a file whatever its encoding, cutting megabytes into games, spreading the work across threads, and collecting what it stores of each game. This crate holds them.
//!
//! - [`PgnFile`]: a PGN file opened as UTF-8, whatever its encoding. The only I/O in the crate.
//! - [`slicer`]: one `&[u8]` per game, cut where the reader finds each game.
//! - [`dispatcher`]: the games of one `&[u8]` handed to worker threads, in chunks of whole games.
//! - [`parallel_reader`]: the games of one `&[u8]` read by several threads with the program's own visitor, each game once.
//! - [`extract_tags_in_game`] and [`extract_tags_in_games`]: the raw `(name, value)` tag pairs of each game ([`GameTags`]).
//! - [`moves_text`]: the movetext of a game's slice.
//! - [`simplified_game_batches`]: one [`SimplifiedGameBatch`] per chunk, each game as its tags and its raw movetext ([`SimplifiedGame`]), a natural unit for a program that stores games in transactions; [`import_simplified_games_from_pgn`] does it from a path.
//! - [`error`]: why a game cannot be read.
//!
//! All of them see the same games, whatever the size of the chunks or the number of threads (`docs/decisions/0018-luigi-cuts-games-where-the-reader-does.md`). The crate stores nothing. A program that wants another shape of concurrency composes the slicer and the extractors itself.

mod parallel;
mod pgn_file;
mod simplified_game_parser;
mod tags;
mod text_encoding;

pub mod dispatcher;
pub mod error;
pub mod moves_text;
pub mod parallel_reader;
pub mod slicer;

use std::io;
use std::path::Path;

pub use error::Error;
pub use pgn_file::PgnFile;
pub use simplified_game_parser::{SimplifiedGame, SimplifiedGameBatch, SimplifiedGameBatches, simplified_game_batches};
pub use tags::{ExtractedTags, GameTags, extract_tags_in_game, extract_tags_in_games};

use dispatcher::DispatchOptions;

/// Every game of the PGN file at `path`, opened as [`PgnFile::open`] opens it, in the batches of [`simplified_game_batches`].
///
/// The file is read and its encoding found before this returns. A program that wants the file mapped, or has its bytes already, calls [`simplified_game_batches`] with them.
///
/// # Errors
///
/// When the file cannot be opened or read.
pub fn import_simplified_games_from_pgn(
    path: impl AsRef<Path>,
    options: DispatchOptions,
) -> io::Result<SimplifiedGameBatches> {
    Ok(simplified_game_batches(PgnFile::open(path)?, options))
}

/// The examples of `crates/luigi/README.md`, run as doc tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExamples;
