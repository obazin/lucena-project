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
    /// A game ends at its result, where a tag section starts after its movetext (its result missing), or at the end of the input.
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
        self.cursor.peek()?;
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
        let mut depth = 0;
        let mut outermost_variation = 0;
        loop {
            cursor.skip_blanks();
            let start = cursor.offset();
            let Some(byte) = cursor.peek() else { break };
            if byte == b'[' {
                if in_movetext {
                    break;
                }
                let tag = cursor.tag();
                if skipping == Skipping::Nothing {
                    skipping = match tag {
                        Ok((name, value)) => Skipping::after(visitor.tag(name, value), Skipping::Nothing),
                        Err(error) => Skipping::after(visitor.error(error), Skipping::Rest),
                    };
                }
                continue;
            }
            if !in_movetext {
                in_movetext = true;
                if skipping == Skipping::Nothing {
                    skipping = Skipping::after(visitor.begin_movetext(), Skipping::Rest);
                }
            }
            match byte {
                b'{' => {
                    let comment = cursor.brace_comment();
                    if skipping == Skipping::Nothing {
                        skipping = match comment {
                            Ok(comment) => Skipping::after(visitor.comment(comment), Skipping::Nothing),
                            Err(error) => Skipping::after(visitor.error(error), Skipping::Rest),
                        };
                    }
                }
                b';' => {
                    let comment = cursor.line_comment();
                    if skipping == Skipping::Nothing {
                        skipping = Skipping::after(visitor.comment(comment), Skipping::Nothing);
                    }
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
                        if skipping == Skipping::Nothing {
                            let error = PgnError::new(start, PgnErrorKind::UnmatchedClosingParenthesis);
                            skipping = Skipping::after(visitor.error(error), Skipping::Rest);
                        }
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
                    if depth == 0 {
                        if skipping == Skipping::Nothing {
                            visitor.result(result);
                        }
                        return;
                    }
                    if skipping == Skipping::Nothing {
                        let error = PgnError::new(start, PgnErrorKind::ResultInVariation);
                        skipping = Skipping::after(visitor.error(error), Skipping::Rest);
                    }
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
