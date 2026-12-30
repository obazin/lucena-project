//! Public type yielded by the tags extractor.

/// Raw tag pairs for one PGN game, in source order.
///
/// Values stay as owned `Vec<u8>` (not `String`) because real-world PGN
/// exports occasionally carry non-UTF-8 bytes in player names and event
/// descriptions; consumers decode when they need a typed view.
#[derive(Debug, Clone)]
pub struct GameTags {
    /// `(name, value)` pairs in source order. Names are ASCII per spec;
    /// values are arbitrary bytes.
    pub tags: Vec<(Vec<u8>, Vec<u8>)>,
}
