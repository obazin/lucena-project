//! Streaming PGN reader: it splits a byte stream into games and calls a visitor for each tag, move, comment, variation and result.
//!
//! It is MIT-licensed, like judith. Its design is in `docs/design.md`, at the root of the repository.
