//! Streaming PGN reader: it splits a byte slice into games and calls a visitor for each tag, move, NAG, comment, variation and result of each.
//!
//! A [`Reader`] reads the whole input in place, game after game: what it finds goes to a [`Visitor`] as slices of the input, never copied, each move as judith's [`San`](judith::San), and nothing is allocated. Each visitor method answers with a [`Control`], which lets the visitor skip what it does not need; faults go to [`Visitor::error`] as a [`PgnError`] and never stop the reading (decision 0010).
//!
//! It is MIT-licensed, like judith. Its design is in `docs/design.md`, at the root of the repository.
//!
//! ```
//! use judith::San;
//! use judith_pgn::{Control, Reader, Visitor};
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
mod movetext;
mod nag;
mod reader;
mod replay;
mod result;
mod tokens;
mod visitor;

pub use error::{PgnError, PgnErrorKind};
pub use nag::Nag;
pub use reader::Reader;
pub use replay::{Replay, ReplayError, ReplayHandler};
pub use result::GameResult;
pub use visitor::{Control, Visitor};
