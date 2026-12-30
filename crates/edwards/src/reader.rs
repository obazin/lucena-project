//! The reader: the games of a byte slice, one after the other, each part handed to a visitor.

use crate::tokens::{BYTE_ORDER_MARK, Cursor, TagLine};
use lucena::San;

use crate::movetext::{self, Glyph};
use crate::{Control, GameResult, Nag, PgnError, PgnErrorKind, Visitor};

/// Reads PGN from a byte slice, a game at a time (decision 0010).
///
/// The input is read in place: tags and comments reach the visitor as slices of it, and nothing is allocated. A file larger than memory is memory-mapped by the caller. A byte-order mark at the start is skipped, and bytes are never checked as UTF-8.
#[derive(Clone, Debug)]
pub struct Reader<'input> {
    cursor: Cursor<'input>,
    /// The last line on which text followed a tag, kept so that it is scanned once.
    tag_line: Option<TagLine<'input>>,
    /// Where the tags of the last game read end.
    movetext: usize,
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
            tag_line: None,
            movetext: start,
        }
    }

    /// Reads the next game, calling `visitor` for each of its parts, and returns what [`Visitor::end_game`] makes of it; `None` when no game is left, only whitespace.
    ///
    /// A game ends at its result, where a tag section starts after its movetext or a tag of the Seven Tag Roster comes again (its result missing), or at the end of the input. Comments followed by a tag, before or among the tags, or by stray text after a tag on its line, are the tag section's, and those before a tag that starts the next game are that game's; others begin the movetext. Closed comments with nothing after them belong to no game.
    ///
    /// ```
    /// use edwards::{Control, GameResult, Reader, Visitor};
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
    pub fn read_game<GameVisitor: Visitor<'input>>(
        &mut self,
        visitor: &mut GameVisitor,
    ) -> Option<GameVisitor::Output> {
        self.cursor.skip_blanks();
        if matches!(self.cursor.peek()?, b'{' | b';') {
            // Closed comments with nothing after them belong to no game.
            let (past, closed) = self.cursor.past_comments();
            if past.peek().is_none() && closed {
                self.cursor = past;
                return None;
            }
        }
        self.movetext = self.cursor.offset();
        self.read_events(visitor);
        Some(visitor.end_game())
    }

    /// The offset in the input of the next token to read, where the next game starts: past the blanks, the byte-order marks and the escaped lines before it, or the input's end.
    ///
    /// Read before each game, it cuts the input into its games:
    ///
    /// ```
    /// use edwards::{Reader, Visitor};
    ///
    /// struct Ignoring;
    ///
    /// impl Visitor<'_> for Ignoring {
    ///     type Output = ();
    ///
    ///     fn end_game(&mut self) {}
    /// }
    ///
    /// let pgn = b"[Event \"A\"]\n\n1. e4 *\n\n[Event \"B\"]\n\n1. d4 *\n";
    /// let mut reader = Reader::new(pgn);
    /// assert_eq!(reader.offset(), 0);
    /// reader.read_game(&mut Ignoring);
    /// assert_eq!(&pgn[reader.offset()..], b"[Event \"B\"]\n\n1. d4 *\n");
    /// assert_eq!(&pgn[reader.movetext_offset()..reader.offset()], b"\n\n1. e4 *\n\n");
    /// ```
    #[must_use]
    pub fn offset(&self) -> usize {
        let mut next = self.cursor.clone();
        next.skip_blanks();
        next.offset()
    }

    /// The offset in the input where the tags of the last game read end, its movetext after it: past the last tag's `]`, or past what the reader skipped of a broken one; the start of the game when it has no tag, and that of the input before any game is read.
    #[must_use]
    pub const fn movetext_offset(&self) -> usize {
        self.movetext
    }

    /// Reads one game's tokens, from its first byte to its end, calling `visitor` for each but those skipped.
    ///
    /// Variations are counted by `depth`, never by recursion, so no nesting exhausts the stack.
    fn read_events<GameVisitor: Visitor<'input>>(&mut self, visitor: &mut GameVisitor) {
        let (cursor, tag_line) = (&mut self.cursor, &mut self.tag_line);
        let mut skipping = Skipping::after(visitor.begin_tags(), Skipping::Nothing);
        let mut in_movetext = false;
        let mut roster = 0;
        let mut tag_comments_end = 0;
        let mut tag_end = None;
        let mut depth = 0;
        let mut outermost_variation = 0;
        loop {
            cursor.skip_blanks();
            let start = cursor.offset();
            let Some(byte) = cursor.peek() else { break };
            if !in_movetext && byte != b'[' && start >= tag_comments_end {
                match next_in_tags(cursor, roster, tag_end, tag_line) {
                    InTags::Comments(tag) => tag_comments_end = tag,
                    InTags::NextGame => break,
                    InTags::Stray(line) => {
                        skipping = fault(skipping, visitor, start, PgnErrorKind::MalformedTag);
                        line.skip_stray_text(cursor);
                        continue;
                    }
                    InTags::Movetext => {
                        in_movetext = true;
                        if skipping == Skipping::Nothing {
                            skipping = Skipping::after(visitor.begin_movetext(), Skipping::Rest);
                        }
                        if skipping == Skipping::Rest {
                            cursor.skip_movetext();
                            return;
                        }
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
                    tag_end = Some(cursor.offset());
                    self.movetext = cursor.offset();
                    skipping = report(skipping, visitor, tag, |visitor, (name, value)| {
                        visitor.tag(name, value)
                    });
                }
                b'{' => skipping = report(skipping, visitor, cursor.brace_comment(), Visitor::comment),
                b';' => skipping = report(skipping, visitor, Ok(cursor.line_comment()), Visitor::comment),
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
                    skipping = close_variation(skipping, visitor, depth);
                    depth -= 1;
                }
                b'$' => {
                    let nag =
                        Nag::from_digits(cursor.nag()).ok_or_else(|| PgnError::new(start, PgnErrorKind::InvalidNag));
                    skipping = report(skipping, visitor, nag, GameVisitor::nag);
                }
                _ => {
                    let word = cursor.word();
                    let Some(result) = read_word_or_result(&mut skipping, visitor, word, start) else {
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

/// What a token in the tag section, neither a `[` nor a comment already placed, is.
enum InTags<'input> {
    /// The first of a run of comments followed by a tag, which ends at this offset: the run is the tag section's.
    Comments(usize),
    /// The first of a run of comments followed by a Seven Tag Roster tag the game holds already: the run and the tag start the next game.
    NextGame,
    /// Stray text after a tag on this line, more tags on the next line, which starts no movetext: the tag section goes on past it.
    Stray(TagLine<'input>),
    /// The movetext's first token.
    Movetext,
}

/// Places the token at `cursor` in a tag section holding the Seven Tag Roster tags of `roster`, its last tag ending at `tag_end`. Comments followed by a tag, or by stray text, are the tag section's, found by one look ahead for the whole run; the stray text is placed at the next call.
fn next_in_tags<'input>(
    cursor: &Cursor<'input>,
    roster: u8,
    tag_end: Option<usize>,
    tag_line: &mut Option<TagLine<'input>>,
) -> InTags<'input> {
    let comment = matches!(cursor.peek(), Some(b'{' | b';'));
    let mut past = if comment {
        cursor.past_comments().0
    } else {
        cursor.clone()
    };
    let offset = past.offset();
    if comment && past.peek() == Some(b'[') {
        return if past.tag().is_ok_and(|(name, _)| roster & roster_bit(name) != 0) {
            InTags::NextGame
        } else {
            InTags::Comments(offset)
        };
    }
    match tag_end.and_then(|end| TagLine::of(tag_line, &past, end)) {
        Some(line) if line.is_before_tag() && !movetext_on_tag_line(&past, roster, &line) => {
            if comment {
                InTags::Comments(offset)
            } else {
                InTags::Stray(line)
            }
        }
        _ => InTags::Movetext,
    }
}

/// Reads a movetext word at `start`: a result is given back, for the reader to end the game with it; any other word is handed to the visitor, a move alone at once, a move number alone dropped, and any other split by [`read_word`].
#[inline]
fn read_word_or_result<'input, GameVisitor: Visitor<'input>>(
    skipping: &mut Skipping,
    visitor: &mut GameVisitor,
    word: &'input [u8],
    start: usize,
) -> Option<GameResult> {
    if movetext::is_move_alone(word) {
        *skipping = read_move(*skipping, visitor, word, start);
        return None;
    }
    if movetext::is_move_number_alone(word) {
        return None;
    }
    // A result starts with `0`, `1` or `*`, which no move does.
    let result = match word.first() {
        Some(b'0' | b'1' | b'*') => GameResult::from_token(movetext::unannotated(word)),
        _ => None,
    };
    if result.is_none() {
        *skipping = read_word(*skipping, visitor, word, start);
    }
    result
}

/// Hands a movetext word at `start` that is a move alone, read as lenient SAN, to [`Visitor::san`], unless it is skipped; a word that is no SAN is left to [`read_refused_word`].
#[inline]
fn read_move<'input, GameVisitor: Visitor<'input>>(
    skipping: Skipping,
    visitor: &mut GameVisitor,
    word: &'input [u8],
    start: usize,
) -> Skipping {
    if skipping != Skipping::Nothing {
        return skipping;
    }
    match San::parse_bytes_lenient(word) {
        Ok(san) => Skipping::after(visitor.san(san, word), Skipping::Nothing),
        Err(_) => read_refused_word(skipping, visitor, word, start),
    }
}

/// Splits a word that looked like a move alone and was refused as SAN, by [`read_word`]: the comma it may end with is dropped (decision 0011), or its fault given. Out of the reader's loop, which few words leave here.
#[cold]
#[inline(never)]
fn read_refused_word<'input, GameVisitor: Visitor<'input>>(
    skipping: Skipping,
    visitor: &mut GameVisitor,
    word: &'input [u8],
    start: usize,
) -> Skipping {
    read_word(skipping, visitor, word, start)
}

/// Hands the move a movetext word at `start` holds, read as lenient SAN past its move number, to [`Visitor::san`], then the NAG of its annotation glyph to [`Visitor::nag`], unless they are skipped: nothing is read while skipping. A word that is no SAN is a fault, its glyph dropped with it, since it annotates no move; a run of `!` and `?` that is no glyph is a fault after its move.
fn read_word<'input, GameVisitor: Visitor<'input>>(
    skipping: Skipping,
    visitor: &mut GameVisitor,
    word: &'input [u8],
    start: usize,
) -> Skipping {
    if skipping != Skipping::Nothing {
        return skipping;
    }
    let parts = movetext::parts(word);
    let mut skipping = skipping;
    if let Some((offset, token)) = parts.san {
        match San::parse_bytes_lenient(token) {
            Ok(san) => skipping = Skipping::after(visitor.san(san, token), Skipping::Nothing),
            Err(error) => return fault(skipping, visitor, start + offset, PgnErrorKind::InvalidSan(error)),
        }
    }
    match parts.glyph {
        Some(Glyph::Nag(nag)) => report(skipping, visitor, Ok(nag), GameVisitor::nag),
        Some(Glyph::Unknown(offset)) => fault(skipping, visitor, start + offset, PgnErrorKind::InvalidNag),
        None => skipping,
    }
}

/// Whether the token at `cursor`, after a tag on `line`, a tag pair opening the next line, starts the movetext: it can start one, and its line ends in a result, or the next line's tag is a Seven Tag Roster tag of `roster`, the game's, which starts the next game. Otherwise it is stray, and the tags after it stay in the game.
fn movetext_on_tag_line(cursor: &Cursor<'_>, roster: u8, line: &TagLine<'_>) -> bool {
    starts_movetext(cursor)
        && (GameResult::from_token(line.last_word(cursor)).is_some()
            || line.next_tag().is_some_and(|name| roster & roster_bit(name) != 0))
}

/// Whether the token at `cursor` can start a movetext: a variation, a NAG, a result, a move number alone, or a word read as SAN past its move number.
fn starts_movetext(cursor: &Cursor<'_>) -> bool {
    if matches!(cursor.peek(), Some(b'(' | b'$')) {
        return true;
    }
    let word = cursor.clone().word();
    if GameResult::from_token(movetext::unannotated(word)).is_some() {
        return true;
    }
    match movetext::parts(word).san {
        Some((_, token)) => San::parse_bytes_lenient(token).is_ok(),
        None => word.first().is_some_and(|&byte| byte == b'.' || byte.is_ascii_digit()),
    }
}

/// Hands a token read to the visitor through `method`, or its fault to [`Visitor::error`], unless it is skipped, and gives what is skipped next.
fn report<'input, GameVisitor: Visitor<'input>, T>(
    skipping: Skipping,
    visitor: &mut GameVisitor,
    token: Result<T, PgnError>,
    method: impl FnOnce(&mut GameVisitor, T) -> Control,
) -> Skipping {
    if skipping != Skipping::Nothing {
        return skipping;
    }
    match token {
        Ok(token) => Skipping::after(method(visitor, token), Skipping::Nothing),
        Err(error) => Skipping::after(visitor.error(error), Skipping::Rest),
    }
}

/// Hands the end of the variation open at `depth` to [`Visitor::end_variation`], unless it is skipped, and gives what is skipped next: nothing once the variation skipped is the one closing.
fn close_variation<'input, GameVisitor: Visitor<'input>>(
    skipping: Skipping,
    visitor: &mut GameVisitor,
    depth: usize,
) -> Skipping {
    match skipping {
        Skipping::Nothing => Skipping::after(visitor.end_variation(), Skipping::Nothing),
        Skipping::Variation(skipped) if skipped == depth => Skipping::Nothing,
        Skipping::Variation(_) | Skipping::Rest => skipping,
    }
}

/// Hands a fault found at `offset` to [`Visitor::error`], unless it is skipped, and gives what is skipped next.
fn fault<'input, GameVisitor: Visitor<'input>>(
    skipping: Skipping,
    visitor: &mut GameVisitor,
    offset: usize,
    kind: PgnErrorKind,
) -> Skipping {
    report(skipping, visitor, Err::<(), _>(PgnError::new(offset, kind)), |_, ()| {
        Control::Continue
    })
}
