//! The games of a PGN text, one slice each.
//!
//! The boundaries are those of the PGN reader, [`edwards::Reader`], never the places where a text looks like a tag: a tag quoted in a comment starts no game, and a game needs no `Event` tag, nor any tag. One pass finds them, the movetexts skipped, without allocating.
//!
//! A slice given to a reader alone reads as in its text, but where a line is damaged: the reader looks at the line after a game's last one to tell stray text from moves, and at the text before a game on its line. [`extract_tags_in_games`](crate::extract_tags_in_games) and [`simplified_game_batches`](crate::simplified_game_batches) read each game in its text.
//!
//! A slice runs from the first token of its game, a tag, a comment before the tags or a move, to the first of the next game. What the reader takes for a game without tags and that holds no move, such as a result written twice, or text starting with a `%` after a result on its line, stays at the end of the slice before it; before the first game, it is left out.

use edwards::{Control, PgnError, PgnErrorKind, Reader, Visitor, read_refused_word};
use lucena::San;

/// The games of a PGN text, in its order, as slices of it.
///
/// ```
/// use luigi::slicer::PerGameSlices;
///
/// let pgn = b"[Event \"A\"]\n\n1. e4 {[Event \"?\"]} *\n\n[White \"b\"]\n\n1. d4 *\n";
/// let games: Vec<&[u8]> = PerGameSlices::new(pgn).collect();
/// assert_eq!(games, [
///     &b"[Event \"A\"]\n\n1. e4 {[Event \"?\"]} *\n\n"[..],
///     b"[White \"b\"]\n\n1. d4 *\n",
/// ]);
/// ```
#[derive(Clone, Debug)]
pub struct PerGameSlices<'input> {
    games: Games<'input>,
}

impl<'input> PerGameSlices<'input> {
    /// The games of `input`.
    #[must_use]
    pub fn new(input: &'input [u8]) -> Self {
        PerGameSlices {
            games: Games::new(input),
        }
    }
}

impl<'input> Iterator for PerGameSlices<'input> {
    type Item = &'input [u8];

    fn next(&mut self) -> Option<&'input [u8]> {
        self.games.next().map(|game| game.slice())
    }
}

/// A game in its text.
///
/// The reader looks at the line after a game's last one to tell stray text from moves, so on a damaged line a slice alone may read otherwise than in its text. The import and the extraction of tags read a game with the reader as it stood before it, which also keeps what it knows of a line several games share.
#[derive(Clone, Debug)]
pub(crate) struct Game<'input> {
    input: &'input [u8],
    reader: Reader<'input>,
    start: usize,
    end: usize,
}

impl<'input> Game<'input> {
    /// The bytes of the game.
    pub(crate) fn slice(&self) -> &'input [u8] {
        self.input.get(self.start..self.end).unwrap_or_default()
    }

    /// Reads the game with `visitor`: what it makes of it, and the game's movetext, the bytes after its last tag but for the blanks before them.
    pub(crate) fn read<GameVisitor: Visitor<'input>>(
        &self,
        visitor: &mut GameVisitor,
    ) -> Option<(GameVisitor::Output, &'input [u8])> {
        let mut reader = self.reader.clone();
        let output = reader.read_game(visitor)?;
        let movetext = self.input.get(reader.movetext_offset()..self.end).unwrap_or_default();
        Some((output, movetext.trim_ascii_start()))
    }
}

/// The games of a PGN text, each in its text: those of [`PerGameSlices`].
#[derive(Clone, Debug)]
pub(crate) struct Games<'input> {
    input: &'input [u8],
    reader: Reader<'input>,
    /// The game whose end is not found yet: the reader before it, and where it starts.
    open: Option<(Reader<'input>, usize)>,
}

impl<'input> Games<'input> {
    pub(crate) fn new(input: &'input [u8]) -> Self {
        Games {
            input,
            reader: Reader::new(input),
            open: None,
        }
    }

    /// The game `open`, which ends at `end`.
    fn close(&self, open: Option<(Reader<'input>, usize)>, end: usize) -> Option<Game<'input>> {
        let (reader, start) = open?;
        Some(Game {
            input: self.input,
            reader,
            start,
            end,
        })
    }
}

impl<'input> Iterator for Games<'input> {
    type Item = Game<'input>;

    fn next(&mut self) -> Option<Game<'input>> {
        loop {
            let before = self.reader.clone();
            let start = before.offset();
            let mut finding = FindingGame {
                input: self.input,
                found: false,
            };
            // A `%` that does not start its line is a word; at the start of a slice, it would escape the line.
            let escaped = self.input.get(start) == Some(&b'%');
            match self.reader.read_game(&mut finding).map(|found| found && !escaped) {
                Some(true) => {
                    let open = self.open.replace((before, start));
                    if open.is_some() {
                        return self.close(open, start);
                    }
                }
                Some(false) => {}
                None => {
                    let open = self.open.take();
                    return self.close(open, self.input.len());
                }
            }
        }
    }
}

/// Whether what the reader takes for a game is one: it has a tag, broken or not, or a move. A movetext after tags is skipped; one without tags is read up to its first move.
struct FindingGame<'input> {
    input: &'input [u8],
    found: bool,
}

impl<'input> Visitor<'input> for FindingGame<'input> {
    type Output = bool;

    fn tag(&mut self, _: &'input [u8], _: &'input [u8]) -> Control {
        self.found = true;
        Control::Continue
    }

    fn begin_movetext(&mut self) -> Control {
        if self.found { Control::Skip } else { Control::Continue }
    }

    fn san(&mut self, _: San, _: &'input [u8]) -> Control {
        self.found = true;
        Control::Stop
    }

    fn error(&mut self, error: PgnError) -> Control {
        match error.kind() {
            PgnErrorKind::MalformedTag | PgnErrorKind::UnterminatedTagValue => {
                self.found = true;
                Control::Continue
            }
            PgnErrorKind::InvalidSan(_) if read_refused_word(self.input, error.offset()).is_some() => {
                self.found = true;
                Control::Stop
            }
            _ => Control::Continue,
        }
    }

    fn end_game(&mut self) -> bool {
        self.found
    }
}

#[cfg(test)]
mod tests {
    use super::PerGameSlices;

    fn slices(input: &[u8]) -> Vec<String> {
        PerGameSlices::new(input)
            .map(|game| String::from_utf8_lossy(game).into_owned())
            .collect()
    }

    #[test]
    fn a_text_without_a_game_has_no_slice() {
        for input in ["", "\n\n", "words that are no move", "{a comment}", "*", "% escaped\n"] {
            assert!(slices(input.as_bytes()).is_empty(), "{input:?}");
        }
    }

    #[test]
    fn a_slice_runs_to_the_next_game() {
        assert_eq!(
            slices(b"[Event \"A\"]\n[White \"a\"]\n\n1. e4 *\n\n[Event \"B\"]\n\n1. d4 *\n\n\n"),
            [
                "[Event \"A\"]\n[White \"a\"]\n\n1. e4 *\n\n",
                "[Event \"B\"]\n\n1. d4 *\n\n\n"
            ]
        );
    }

    #[test]
    fn a_game_needs_no_event_tag() {
        assert_eq!(
            slices(b"[White \"a\"]\n\n1. e4 *\n[Site \"s\"]\n[Event \"B\"]\n\n1. d4 *\n"),
            ["[White \"a\"]\n\n1. e4 *\n", "[Site \"s\"]\n[Event \"B\"]\n\n1. d4 *\n"]
        );
    }

    #[test]
    fn a_game_needs_no_tag() {
        assert_eq!(slices(b"1. e4 e5 *\n\n1. d4 *\n"), ["1. e4 e5 *\n\n", "1. d4 *\n"]);
        assert_eq!(slices(b"1. e2e4 *\n\n1. Pd4 *\n"), ["1. e2e4 *\n\n", "1. Pd4 *\n"]);
    }

    #[test]
    fn a_tag_quoted_in_a_comment_starts_no_game() {
        let game = "[Event \"A\"]\n\n1. e4 {see\nthe [Event \"X\"]\n} e5 (1... c5 ; [Event \"Y\"]\n) *\n";
        assert_eq!(slices(game.as_bytes()), [game]);
    }

    #[test]
    fn what_is_no_game_stays_after_the_one_before_it() {
        assert_eq!(
            slices(b"stray *\n[Event \"A\"]\n\n0-1\n\n0-1\n\n[Event \"B\"]\n\n*\n{end}\n"),
            ["[Event \"A\"]\n\n0-1\n\n0-1\n\n", "[Event \"B\"]\n\n*\n{end}\n"]
        );
        assert_eq!(slices(b"1. e4 1-0 % 2. d4\n"), ["1. e4 1-0 % 2. d4\n"]);
    }

    #[test]
    fn a_comment_before_the_tags_is_their_game_s() {
        assert_eq!(
            slices(b"[Event \"A\"]\n\n*\n\n{B}\n[Event \"B\"]\n\n*\n"),
            ["[Event \"A\"]\n\n*\n\n", "{B}\n[Event \"B\"]\n\n*\n"]
        );
    }

    #[test]
    fn a_comment_left_open_ends_with_its_game() {
        assert_eq!(
            slices(b"[Event \"A\"]\n\n1. e4 { open\n\n[Event \"B\"]\n\n1. d4 *\n"),
            ["[Event \"A\"]\n\n1. e4 { open\n\n", "[Event \"B\"]\n\n1. d4 *\n"]
        );
    }
}
