//! Public API of the tags extractor.
//!
//! # Two outcomes per game
//!
//! - `Ok(g)` — tags parsed successfully.
//! - `Err(`[`crate::Error::Tokeniser`]`)` — a comment is left open.
//!
//! No per-game rejection variant: see [`super::visitor`].

use super::types::GameTags;
use super::visitor::{GameTagsVisitor, LocatedTags};

/// Extract tags for **exactly one** game in `bytes`.
///
/// Returns:
/// - `Some(Ok(g))` — parsed successfully.
/// - `Some(Err(Error::Tokeniser(_)))` — a comment is left open.
/// - `None` — `bytes` contained no game.
///
/// # Example
///
/// ```
/// use luigi::extract_tags_in_game;
///
/// let one_game = b"[Event \"World Cup\"]\n[White \"Carlsen\"]\n\n1. e4 *\n";
/// let g = extract_tags_in_game(one_game).unwrap().unwrap();
/// assert_eq!(g.tags[0].0, b"Event");
/// assert_eq!(g.tags[0].1, b"World Cup");
/// ```
#[must_use]
pub fn extract_tags_in_game(bytes: &[u8]) -> Option<crate::error::Result<GameTags>> {
    extract_tags_in_games(bytes).next()
}

/// Extract tags for **every game** in `bytes`. Yields one
/// `Result<GameTags, Error>` per game until the buffer is exhausted.
///
/// # Example
///
/// ```
/// use luigi::extract_tags_in_games;
///
/// let two = b"[Event \"A\"]\n\n1. e4 *\n\n[Event \"B\"]\n\n1. d4 *\n";
/// let events: Vec<Vec<u8>> = extract_tags_in_games(two)
///     .filter_map(|r| r.ok())
///     .map(|g| g.tags[0].1.clone())
///     .collect();
/// assert_eq!(events, vec![b"A".to_vec(), b"B".to_vec()]);
/// ```
#[must_use]
pub fn extract_tags_in_games(bytes: &[u8]) -> ExtractedTags<'_> {
    ExtractedTags {
        inner: edwards::Reader::new(bytes),
        visitor: GameTagsVisitor::new(bytes),
    }
}

/// Iterator returned by [`extract_tags_in_games`]. Yields one
/// `Result<GameTags, Error>` per game.
pub struct ExtractedTags<'a> {
    inner: edwards::Reader<'a>,
    visitor: GameTagsVisitor<'a>,
}

impl ExtractedTags<'_> {
    /// The next game's tags, with where the game starts.
    pub(crate) fn next_located(&mut self) -> Option<LocatedTags> {
        self.inner.read_game(&mut self.visitor)
    }
}

impl Iterator for ExtractedTags<'_> {
    type Item = crate::error::Result<GameTags>;

    fn next(&mut self) -> Option<Self::Item> {
        self.next_located().map(|game| game.tags)
    }
}

#[cfg(test)]
mod tests {
    use super::super::types::GameTags;
    use super::extract_tags_in_games;

    fn read_all(pgn: &[u8]) -> Vec<GameTags> {
        extract_tags_in_games(pgn)
            .collect::<Result<Vec<_>, _>>()
            .expect("hand-crafted fixtures must not produce tokeniser errors")
    }

    #[test]
    fn captures_tags_in_source_order() {
        let pgn = b"[Event \"X\"]\n[White \"W\"]\n[Black \"B\"]\n[Result \"*\"]\n\n*\n";
        let games = read_all(pgn);
        assert_eq!(games.len(), 1);
        let names: Vec<&[u8]> = games[0].tags.iter().map(|(k, _)| k.as_slice()).collect();
        assert_eq!(
            names,
            vec![
                b"Event".as_ref(),
                b"White".as_ref(),
                b"Black".as_ref(),
                b"Result".as_ref()
            ]
        );
    }

    #[test]
    fn captures_values_as_raw_bytes() {
        let pgn = b"[Event \"Knights' Cup\"]\n\n1. e4 *\n";
        let g = &read_all(pgn)[0];
        assert_eq!(g.tags[0].0, b"Event");
        assert_eq!(g.tags[0].1, b"Knights' Cup");
    }

    #[test]
    fn movetext_is_ignored_completely() {
        // Illegal SAN, a variation, and a comment — the positions
        // visitor would react to all of them. The tags visitor passes
        // them through and surfaces only the tag pairs.
        let pgn = b"[Event \"A\"]\n\n1. e4 Kxe7 {weird} (1... c5) 2. Nf3 *\n";
        let g = &read_all(pgn)[0];
        assert_eq!(g.tags.len(), 1);
        assert_eq!(g.tags[0].0, b"Event");
    }

    #[test]
    fn malformed_fen_tag_is_still_captured_as_bytes() {
        // The positions visitor rejects on malformed `[FEN]`. The tags
        // visitor never validates — it stores the bytes verbatim.
        let pgn = b"[Event \"A\"]\n[FEN \"garbage\"]\n\n1. e4 *\n";
        let g = &read_all(pgn)[0];
        assert_eq!(g.tags.len(), 2);
        assert_eq!(g.tags[1].0, b"FEN");
        assert_eq!(g.tags[1].1, b"garbage");
    }

    #[test]
    fn multiple_games_yield_independent_tag_sets() {
        let pgn = b"[Event \"A\"]\n\n1. e4 *\n\n[Event \"B\"]\n\n1. d4 *\n";
        let games = read_all(pgn);
        assert_eq!(games.len(), 2);
        assert_eq!(games[0].tags[0].1, b"A");
        assert_eq!(games[1].tags[0].1, b"B");
    }
}
