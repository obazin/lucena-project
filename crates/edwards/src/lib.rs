//! Streaming PGN reader: it splits a byte slice into games and calls a visitor for each tag, move, NAG, comment, variation and result of each, and a replayer that plays each game's main line through lucena.
//!
//! A [`Reader`] reads the whole input in place, game after game: what it finds goes to a [`Visitor`] as slices of the input, never copied, each move as lucena's [`San`](lucena::San), and nothing is allocated. Each visitor method answers with a [`Control`], which lets the visitor skip what it does not need; faults go to [`Visitor::error`] as a [`PgnError`] and never stop the reading (decision 0010). A [`Replay`] is such a visitor: it converts each move of a game's main line to lucena's [`Move`](lucena::Move) and plays it, from the game's `FEN` tag when it has one, and hands a [`ReplayHandler`] each move with the position before it, then the final position and the result.
//!
//! It is MIT-licensed, like lucena. Its design is in `docs/design.md`, at the root of the repository.
//!
//! ```
//! use lucena::San;
//! use edwards::{Control, Reader, Visitor};
//!
//! /// The number of tags of each game, and its moves, each written in the standard's form.
//! #[derive(Default)]
//! struct Game {
//!     tags: usize,
//!     moves: Vec<String>,
//! }
//!
//! impl Visitor<'_> for Game {
//!     type Output = (usize, Vec<String>);
//!
//!     fn tag(&mut self, _name: &[u8], _value: &[u8]) -> Control {
//!         self.tags += 1;
//!         Control::Continue
//!     }
//!
//!     fn san(&mut self, san: San, _token: &[u8]) -> Control {
//!         self.moves.push(san.to_string());
//!         Control::Continue
//!     }
//!
//!     fn end_game(&mut self) -> (usize, Vec<String>) {
//!         let game = core::mem::take(self);
//!         (game.tags, game.moves)
//!     }
//! }
//!
//! let pgn = b"[Event \"Casual\"]\n[Result \"1-0\"]\n\n1. e4 e5 2. Qh5 Nc6 3. Bc4 Nf6?? 4. Qxf7# 1-0\n";
//! let mut reader = Reader::new(pgn);
//! let moves = ["e4", "e5", "Qh5", "Nc6", "Bc4", "Nf6", "Qxf7#"];
//! assert_eq!(reader.read_game(&mut Game::default()), Some((2, moves.map(String::from).to_vec())));
//! assert_eq!(reader.read_game(&mut Game::default()), None);
//! ```

mod error;
mod fen_tag;
#[cfg(feature = "line-hash")]
mod main_line;
mod movetext;
mod nag;
mod reader;
mod replay;
mod result;
mod start_tags;
mod tokens;
mod visitor;
mod words;

pub use error::{PgnError, PgnErrorKind};
pub use fen_tag::read_fen_tag;
#[cfg(feature = "line-hash")]
pub use main_line::{GameStart, GameStartError, MainLineError, main_line, main_line_hash};
pub use nag::Nag;
pub use reader::Reader;
pub use replay::{Replay, ReplayError, ReplayHandler};
pub use result::GameResult;
pub use visitor::{Control, Visitor};
pub use words::{Word, WrittenMove, read_refused_word, read_word};

/// The examples of `crates/edwards/README.md`, run as doc tests.
#[cfg(all(doctest, feature = "line-hash"))]
#[doc = include_str!("../README.md")]
struct ReadmeExamples;
