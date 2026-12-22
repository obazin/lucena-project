//! The reader: the games of a byte slice, one after the other, each part handed to a visitor.

use crate::tokens::Cursor;
use crate::{Control, GameResult, PgnError, PgnErrorKind, Visitor};

/// The byte-order mark of UTF-8, skipped at the start of the input.
const BYTE_ORDER_MARK: [u8; 3] = [0xEF, 0xBB, 0xBF];

/// Reads PGN from a byte slice, a game at a time (decision 0010).
///
/// The input is read in place: tags and comments reach the visitor as slices of it, and nothing is allocated. A file larger than memory is memory-mapped by the caller. A byte-order mark at the start is skipped, and bytes are never checked as UTF-8.
#[derive(Clone, Debug)]
pub struct Reader<'input> {
    cursor: Cursor<'input>,
}

/// What the reader leaves out of the visitor's sight.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Skipping {
    /// Nothing: every event goes to the visitor.
    Nothing,
    /// The variation open at this depth, up to its closing parenthesis.
    Variation(usize),
    /// The rest of the game.
    Rest,
}

impl Skipping {
    /// What follows a visitor's answer, `skipped` being what its `Skip` skips.
    const fn after(control: Control, skipped: Skipping) -> Skipping {
        match control {
            Control::Continue => Skipping::Nothing,
            Control::Skip => skipped,
            Control::Stop => Skipping::Rest,
        }
    }
}

/// The bit of a tag of the Seven Tag Roster (PGN standard, section 8.1.1), which a game holds once; 0 for any other tag.
fn roster_bit(name: &[u8]) -> u8 {
    match name {
        b"Event" => 1,
        b"Site" => 1 << 1,
        b"Date" => 1 << 2,
        b"Round" => 1 << 3,
        b"White" => 1 << 4,
        b"Black" => 1 << 5,
        b"Result" => 1 << 6,
        _ => 0,
    }
}

impl<'input> Reader<'input> {
    /// A reader at the start of `input`, past its byte-order mark if it has one.
    #[must_use]
    pub fn new(input: &'input [u8]) -> Reader<'input> {
        let start = if input.starts_with(&BYTE_ORDER_MARK) {
            BYTE_ORDER_MARK.len()
        } else {
            0
        };
        Reader {
            cursor: Cursor::new(input, start),
        }
    }

    /// Reads the next game, calling `visitor` for each of its parts, and returns what [`Visitor::end_game`] makes of it; `None` when no game is left, only whitespace.
    ///
    /// A game ends at its result, where a tag section starts after its movetext or a tag of the Seven Tag Roster comes again (its result missing), or at the end of the input. Comments followed by a tag, before or among the tags, are the tag section's, and those before a tag that starts the next game are that game's; others begin the movetext. Closed comments with nothing after them belong to no game.
    ///
    /// ```
    /// use judith_pgn::{Control, GameResult, Reader, Visitor};
    ///
    /// /// The `Event` tag and the result of each game.
    /// #[derive(Default)]
    /// struct Summary<'input> {
    ///     event: &'input [u8],
    ///     result: Option<GameResult>,
    /// }
    ///
    /// impl<'input> Visitor<'input> for Summary<'input> {
    ///     type Output = (&'input [u8], Option<GameResult>);
    ///
    ///     fn tag(&mut self, name: &'input [u8], value: &'input [u8]) -> Control {
    ///         if name == b"Event" {
    ///             self.event = value;
    ///         }
    ///         Control::Continue
    ///     }
    ///
    ///     fn result(&mut self, result: GameResult) -> Control {
    ///         self.result = Some(result);
    ///         Control::Continue
    ///     }
    ///
    ///     fn end_game(&mut self) -> Self::Output {
    ///         (core::mem::take(&mut self.event), self.result.take())
    ///     }
    /// }
    ///
    /// let pgn = b"[Event \"First\"]\n\n1. e4 e5 1-0\n\n[Event \"Second\"]\n\n1. d4 *\n";
    /// let mut reader = Reader::new(pgn);
    /// let mut summary = Summary::default();
    /// assert_eq!(reader.read_game(&mut summary), Some((&b"First"[..], Some(GameResult::WhiteWins))));
    /// assert_eq!(reader.read_game(&mut summary), Some((&b"Second"[..], Some(GameResult::Unknown))));
    /// assert_eq!(reader.read_game(&mut summary), None);
    /// ```
    pub fn read_game<V: Visitor<'input>>(&mut self, visitor: &mut V) -> Option<V::Output> {
        self.cursor.skip_blanks();
        if matches!(self.cursor.peek()?, b'{' | b';') {
            // Closed comments with nothing after them belong to no game.
            let (past, closed) = self.cursor.past_comments();
            if past.peek().is_none() && closed {
                self.cursor = past;
                return None;
            }
        }
        self.read_events(visitor);
        Some(visitor.end_game())
    }

    /// Reads one game's tokens, from its first byte to its end, calling `visitor` for each but those skipped.
    ///
    /// Variations are counted by `depth`, never by recursion, so no nesting exhausts the stack.
    fn read_events<V: Visitor<'input>>(&mut self, visitor: &mut V) {
        let cursor = &mut self.cursor;
        let mut skipping = Skipping::after(visitor.begin_tags(), Skipping::Nothing);
        let mut in_movetext = false;
        let mut roster = 0;
        let mut tag_comments_end = 0;
        let mut depth = 0;
        let mut outermost_variation = 0;
        loop {
            cursor.skip_blanks();
            let start = cursor.offset();
            let Some(byte) = cursor.peek() else { break };
            if !in_movetext && byte != b'[' && start >= tag_comments_end {
                // Comments followed by a tag are the tag section's: one look ahead places the whole run.
                let comment = matches!(byte, b'{' | b';');
                let tag = comment
                    .then(|| cursor.past_comments().0)
                    .filter(|past| past.peek() == Some(b'['));
                if let Some(mut tag) = tag {
                    tag_comments_end = tag.offset();
                    if tag.tag().is_ok_and(|(name, _)| roster & roster_bit(name) != 0) {
                        // The comments go with the tag, which starts the next game.
                        break;
                    }
                } else {
                    in_movetext = true;
                    if skipping == Skipping::Nothing {
                        skipping = Skipping::after(visitor.begin_movetext(), Skipping::Rest);
                    }
                }
            }
            match byte {
                b'[' if in_movetext && cursor.at_tag() => break,
                b'[' if !in_movetext => {
                    let tag = cursor.tag();
                    if let Ok((name, _)) = tag {
                        let bit = roster_bit(name);
                        if roster & bit != 0 {
                            cursor.rewind(start);
                            break;
                        }
                        roster |= bit;
                    }
                    skipping = report(skipping, visitor, tag, |visitor, (name, value)| {
                        visitor.tag(name, value)
                    });
                }
                b'{' => {
                    let comment = cursor.brace_comment();
                    skipping = report(skipping, visitor, comment, Visitor::comment);
                }
                b';' => {
                    let comment = cursor.line_comment();
                    skipping = report(skipping, visitor, Ok(comment), Visitor::comment);
                }
                b'(' => {
                    cursor.advance();
                    if depth == 0 {
                        outermost_variation = start;
                    }
                    depth += 1;
                    if skipping == Skipping::Nothing {
                        skipping = Skipping::after(visitor.begin_variation(), Skipping::Variation(depth));
                    }
                }
                b')' => {
                    cursor.advance();
                    if depth == 0 {
                        skipping = fault(skipping, visitor, start, PgnErrorKind::UnmatchedClosingParenthesis);
                        continue;
                    }
                    match skipping {
                        Skipping::Nothing => skipping = Skipping::after(visitor.end_variation(), Skipping::Nothing),
                        Skipping::Variation(skipped) if skipped == depth => skipping = Skipping::Nothing,
                        Skipping::Variation(_) | Skipping::Rest => {}
                    }
                    depth -= 1;
                }
                b'$' => {
                    cursor.nag();
                }
                _ => {
                    let Some(result) = GameResult::from_token(cursor.word()) else {
                        continue;
                    };
                    if depth > 0 {
                        skipping = fault(skipping, visitor, start, PgnErrorKind::ResultInVariation);
                        continue;
                    }
                    if skipping == Skipping::Nothing {
                        visitor.result(result);
                    }
                    return;
                }
            }
        }
        if !in_movetext && skipping == Skipping::Nothing {
            visitor.begin_movetext();
        }
        if depth > 0 && skipping != Skipping::Rest {
            visitor.error(PgnError::new(outermost_variation, PgnErrorKind::UnclosedVariation));
        }
    }
}

/// Hands a token read to the visitor through `method`, or its fault to [`Visitor::error`], unless it is skipped, and gives what is skipped next.
fn report<'input, V: Visitor<'input>, T>(
    skipping: Skipping,
    visitor: &mut V,
    token: Result<T, PgnError>,
    method: impl FnOnce(&mut V, T) -> Control,
) -> Skipping {
    if skipping != Skipping::Nothing {
        return skipping;
    }
    match token {
        Ok(token) => Skipping::after(method(visitor, token), Skipping::Nothing),
        Err(error) => Skipping::after(visitor.error(error), Skipping::Rest),
    }
}

/// Hands a fault found at `offset` to [`Visitor::error`], unless it is skipped, and gives what is skipped next.
fn fault<'input, V: Visitor<'input>>(
    skipping: Skipping,
    visitor: &mut V,
    offset: usize,
    kind: PgnErrorKind,
) -> Skipping {
    report(skipping, visitor, Err::<(), _>(PgnError::new(offset, kind)), |_, ()| {
        Control::Continue
    })
}
