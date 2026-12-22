//! Streaming PGN reader: it splits a byte slice into games and calls a visitor for each tag, comment, variation and result of each.
//!
//! A [`Reader`] reads the whole input in place, game after game: what it finds goes to a [`Visitor`] as slices of the input, never copied, and nothing is allocated. Each visitor method answers with a [`Control`], which lets the visitor skip what it does not need; faults go to [`Visitor::error`] as a [`PgnError`] and never stop the reading (decision 0010).
//!
//! It is MIT-licensed, like judith. Its design is in `docs/design.md`, at the root of the repository.
//!
//! ```
//! use judith_pgn::{Control, Reader, Visitor};
//!
//! /// Counts the tags of each game.
//! struct Tags(usize);
//!
//! impl Visitor<'_> for Tags {
//!     type Output = usize;
//!
//!     fn tag(&mut self, _name: &[u8], _value: &[u8]) -> Control {
//!         self.0 += 1;
//!         Control::Continue
//!     }
//!
//!     fn begin_movetext(&mut self) -> Control {
//!         Control::Skip
//!     }
//!
//!     fn end_game(&mut self) -> usize {
//!         core::mem::take(&mut self.0)
//!     }
//! }
//!
//! let pgn = b"[Event \"Casual\"]\n[Result \"1-0\"]\n\n1. e4 e5 2. Qh5 Nc6 3. Bc4 Nf6 4. Qxf7# 1-0\n";
//! let mut reader = Reader::new(pgn);
//! assert_eq!(reader.read_game(&mut Tags(0)), Some(2));
//! assert_eq!(reader.read_game(&mut Tags(0)), None);
//! ```

mod error;
mod movetext;
mod nag;
mod reader;
mod result;
mod tokens;
mod visitor;

pub use error::{PgnError, PgnErrorKind};
pub use nag::Nag;
pub use reader::Reader;
pub use result::GameResult;
pub use visitor::{Control, Visitor};
