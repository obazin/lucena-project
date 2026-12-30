//! The tags of each game: raw `(name, value)` byte pairs, in the order the game writes them.
//!
//! Public items are re-exported at the crate root; this module's path is an implementation detail.

mod iter;
mod types;
mod visitor;

pub use iter::{ExtractedTags, extract_tags_in_game, extract_tags_in_games};
pub use types::GameTags;
