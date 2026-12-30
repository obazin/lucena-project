//! The tags of each game: raw `(name, value)` byte pairs, in the order the game writes them.
//!
//! Public items are re-exported at the crate root; this module's path is an implementation detail.

use edwards::{Control, PgnError, PgnErrorKind, Visitor};

use crate::error::{Error, Result};
use crate::slicer::{Game, Games};

/// The raw tag pairs of one PGN game, in its order.
///
/// Values are bytes, not a `String`: a text read from elsewhere than a [`PgnFile`](crate::PgnFile) may hold bytes that are not UTF-8 in the names of players and events. A program decodes them when it needs a typed view.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GameTags {
    pairs: Vec<(Vec<u8>, Vec<u8>)>,
}

impl GameTags {
    /// The `(name, value)` pairs: the names are ASCII, the values any bytes, their escapes left as they are.
    #[must_use]
    pub fn pairs(&self) -> &[(Vec<u8>, Vec<u8>)] {
        &self.pairs
    }

    /// The pairs, taken.
    #[must_use]
    pub fn into_pairs(self) -> Vec<(Vec<u8>, Vec<u8>)> {
        self.pairs
    }
}

/// The tags of the first game of `bytes`, or `None` when it holds no game.
///
/// ```
/// use luigi::extract_tags_in_game;
///
/// let game = b"[Event \"World Cup\"]\n[White \"Carlsen\"]\n\n1. e4 *\n";
/// let tags = extract_tags_in_game(game).unwrap().unwrap();
/// assert_eq!(tags.pairs()[0], (b"Event".to_vec(), b"World Cup".to_vec()));
/// ```
#[must_use]
pub fn extract_tags_in_game(bytes: &[u8]) -> Option<Result<GameTags>> {
    extract_tags_in_games(bytes).next()
}

/// The tags of every game of `bytes`, or why a game cannot be read: the games [`PerGameSlices`](crate::slicer::PerGameSlices) gives, one item each.
///
/// ```
/// use luigi::extract_tags_in_games;
///
/// let pgn = b"[Event \"A\"]\n\n1. e4 *\n\n[Event \"B\"]\n\n1. d4 *\n";
/// let events: Vec<Vec<u8>> = extract_tags_in_games(pgn)
///     .filter_map(Result::ok)
///     .map(|tags| tags.pairs()[0].1.clone())
///     .collect();
/// assert_eq!(events, [b"A", b"B"]);
/// ```
#[must_use]
pub fn extract_tags_in_games(bytes: &[u8]) -> ExtractedTags<'_> {
    ExtractedTags {
        games: Games::new(bytes),
    }
}

/// The tags of each game of a text, as [`extract_tags_in_games`] gives them.
#[derive(Clone, Debug)]
pub struct ExtractedTags<'input> {
    games: Games<'input>,
}

impl Iterator for ExtractedTags<'_> {
    type Item = Result<GameTags>;

    fn next(&mut self) -> Option<Self::Item> {
        let game = self.games.next()?;
        Some(read_game(&game).map(|(tags, _)| tags))
    }
}

/// The tags and the movetext of `game`, read to its end.
pub(crate) fn read_game<'input>(game: &Game<'input>) -> Result<(GameTags, &'input [u8])> {
    let (tags, movetext) = game
        .read(&mut CollectingTags::default())
        .unwrap_or((Ok(GameTags::default()), &[]));
    Ok((tags?, movetext))
}

/// Collects the tags of a game, copied as they are, and looks for a comment left open after them.
#[derive(Default)]
struct CollectingTags {
    pairs: Vec<(Vec<u8>, Vec<u8>)>,
    fault: Option<PgnError>,
    /// Whether the game has a tag so far, broken or not.
    has_tag: bool,
}

impl CollectingTags {
    /// A tag was read. A comment left open before the first one ends where it stands, and hides no move after it: the game is read.
    fn see_tag(&mut self) {
        if !std::mem::replace(&mut self.has_tag, true) {
            self.fault = None;
        }
    }
}

impl<'input> Visitor<'input> for CollectingTags {
    type Output = Result<GameTags>;

    fn tag(&mut self, name: &'input [u8], value: &'input [u8]) -> Control {
        self.see_tag();
        self.pairs.push((name.to_vec(), value.to_vec()));
        Control::Continue
    }

    fn error(&mut self, error: PgnError) -> Control {
        match error.kind() {
            PgnErrorKind::UnterminatedComment => {
                self.fault.get_or_insert(error);
            }
            PgnErrorKind::MalformedTag | PgnErrorKind::UnterminatedTagValue => self.see_tag(),
            _ => {}
        }
        Control::Continue
    }

    fn end_game(&mut self) -> Result<GameTags> {
        self.has_tag = false;
        let pairs = std::mem::take(&mut self.pairs);
        match self.fault.take() {
            Some(fault) => Err(Error::OpenComment(fault)),
            None => Ok(GameTags { pairs }),
        }
    }
}

#[cfg(test)]
mod tests {
    use edwards::PgnErrorKind;

    use super::{extract_tags_in_game, extract_tags_in_games};
    use crate::error::Error;

    /// The names and values of the tags of each game of `pgn`.
    fn read_all(pgn: &[u8]) -> Vec<Vec<(String, String)>> {
        let text = |bytes: &Vec<u8>| String::from_utf8_lossy(bytes).into_owned();
        extract_tags_in_games(pgn)
            .map(|tags| {
                let pairs = tags.unwrap().into_pairs();
                pairs.iter().map(|(name, value)| (text(name), text(value))).collect()
            })
            .collect()
    }

    fn pair(name: &str, value: &str) -> (String, String) {
        (name.to_owned(), value.to_owned())
    }

    #[test]
    fn tags_are_given_in_the_order_of_the_game() {
        let pgn = b"[Event \"X\"]\n[White \"W\"]\n[Black \"B\"]\n[Result \"*\"]\n\n*\n";
        assert_eq!(
            read_all(pgn),
            [[
                pair("Event", "X"),
                pair("White", "W"),
                pair("Black", "B"),
                pair("Result", "*")
            ]]
        );
    }

    #[test]
    fn values_are_raw_bytes_and_never_checked() {
        assert_eq!(
            read_all(b"[Event \"Knights' Cup\"]\n[FEN \"garbage\"]\n\n1. e4 *\n"),
            [[pair("Event", "Knights' Cup"), pair("FEN", "garbage")]]
        );
    }

    #[test]
    fn the_moves_are_not_checked() {
        assert_eq!(
            read_all(b"[Event \"A\"]\n\n1. e4 Kxe7 {weird} (1... c5) 2. Nf3 *\n"),
            [[pair("Event", "A")]]
        );
    }

    #[test]
    fn each_game_has_its_own_tags() {
        assert_eq!(
            read_all(b"[Event \"A\"]\n\n1. e4 *\n\n[Event \"B\"]\n\n1. d4 *\n\n1. c4 *\n"),
            [vec![pair("Event", "A")], vec![pair("Event", "B")], vec![]]
        );
    }

    #[test]
    fn a_comment_left_open_is_the_game_s_error_with_its_offset() {
        let error = extract_tags_in_game(b"[Event \"A\"]\n\n1. e4 { open")
            .unwrap()
            .unwrap_err();
        let Error::OpenComment(fault) = error;
        assert_eq!(fault.kind(), PgnErrorKind::UnterminatedComment);
        assert_eq!(fault.offset(), 19);
        assert_eq!(
            std::error::Error::source(&error).map(ToString::to_string),
            Some(fault.to_string())
        );
        assert!(extract_tags_in_game(b"no game").is_none());
    }

    /// A comment left open after a result stands before the tags of the next game, which end it: that game is whole.
    #[test]
    fn a_comment_left_open_before_the_tags_refuses_no_game() {
        assert_eq!(
            read_all(b"[Event \"A\"]\n\n1. e4 1-0 {White resigns\n\n[Event \"B\"]\n\n1. d4 *\n"),
            [[pair("Event", "A")], [pair("Event", "B")]]
        );
        for open in [
            &b"{open 1. e4 *"[..],
            b"[Event \"A\"]\n{open 1. e4 *\n[Site \"s\"]\n\n1. d4 *\n",
        ] {
            let pgn = [&b"1. d4 *\n\n"[..], open].concat();
            let refused = extract_tags_in_games(&pgn).filter(Result::is_err).count();
            let games = extract_tags_in_games(&pgn).count();
            assert_eq!(refused, games - 1, "{}", pgn.escape_ascii());
        }
    }
}
