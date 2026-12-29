//! The visitor: what a program does with each part of a game, and how it steers the reading.

use lucena::San;

use crate::{GameResult, Nag, PgnError};

/// What the reader does after a visitor's method returns.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Control {
    /// Read on.
    Continue,
    /// Skip a part of the game, read but reported to no one: from [`Visitor::begin_movetext`], the movetext, its result included; from [`Visitor::begin_variation`], the variation up to its closing parenthesis; from [`Visitor::error`], the rest of the game. From any other method, the same as `Continue`.
    Skip,
    /// End the game at once: its rest is read without a call to the visitor, then [`Visitor::end_game`] is called.
    Stop,
}

/// What a program does with the games a [`Reader`](crate::Reader) reads.
///
/// For each game the reader calls, in the order of the input: [`begin_tags`](Visitor::begin_tags), [`tag`](Visitor::tag) for each tag pair and [`comment`](Visitor::comment) for the comments before or among them, [`begin_movetext`](Visitor::begin_movetext), then for the movetext, in its order, [`san`](Visitor::san) for each move, [`nag`](Visitor::nag) for each NAG or annotation glyph, [`comment`](Visitor::comment), and [`begin_variation`](Visitor::begin_variation) and [`end_variation`](Visitor::end_variation) around each variation, then [`result`](Visitor::result) when the game ends at its result, and [`end_game`](Visitor::end_game), whose value [`Reader::read_game`](crate::Reader::read_game) returns. [`error`](Visitor::error) comes wherever a fault is found. Every method but `end_game` has a default that does nothing and continues, so a visitor writes only those it needs.
///
/// The slices handed out borrow the input for `'input`, so a visitor may keep them: a tag's value is the input's bytes between the quotes, never copied.
pub trait Visitor<'input> {
    /// What the visitor makes of a game.
    type Output;

    /// A game begins, with its tag section, which may be empty.
    fn begin_tags(&mut self) -> Control {
        Control::Continue
    }

    /// A tag pair (PGN standard, section 8.1): its name, and its value as the bytes between the quotes, an escaped quote or backslash left as written (`\"` and `\\`). Read leniently, the value ends at the quote followed by the tag's `]`, so it may hold quotes and line feeds.
    fn tag(&mut self, name: &'input [u8], value: &'input [u8]) -> Control {
        let _ = (name, value);
        Control::Continue
    }

    /// The tag section is over and the movetext begins; it may be empty. `Skip` skips the whole movetext, its result included.
    fn begin_movetext(&mut self) -> Control {
        Control::Continue
    }

    /// A comment (PGN standard, section 5): the bytes between the braces of a brace comment, or after the semicolon of a line comment up to the end of its line, without the line feed and a carriage return before it.
    fn comment(&mut self, comment: &'input [u8]) -> Control {
        let _ = comment;
        Control::Continue
    }

    /// A move (PGN standard, section 8.2.3), read as lenient SAN (`San::parse_bytes_lenient`, decision 0008): `san` the move, written in the standard's form by its `Display`, and `token` the bytes it was read from: the word without the move number before it (section 8.2.2), the `e.p.`, the annotation glyph and the one `.` or `,` after it. A `+` or a `#` standing apart from its move is dropped, the move given without a suffix (decision 0011). A word of the movetext that is no SAN goes to [`Visitor::error`] as [`PgnErrorKind::InvalidSan`](crate::PgnErrorKind::InvalidSan).
    fn san(&mut self, san: San, token: &'input [u8]) -> Control {
        let _ = (san, token);
        Control::Continue
    }

    /// A NAG (PGN standard, section 8.2.4), in its place in the movetext. An annotation glyph glued to a move or standing alone, `!`, `?`, `!!`, `??`, `!?` or `?!` (section 8.2.3.8), is given as its NAG, 1 to 6, after the move.
    fn nag(&mut self, nag: Nag) -> Control {
        let _ = nag;
        Control::Continue
    }

    /// A variation begins (PGN standard, section 8.2.5): its moves are an alternative to the last move read. `Skip` skips it to its closing parenthesis, which is not reported either.
    fn begin_variation(&mut self) -> Control {
        Control::Continue
    }

    /// The variation last begun ends.
    fn end_variation(&mut self) -> Control {
        Control::Continue
    }

    /// The game's result (PGN standard, section 8.2.6), which ends the game. It is never checked against the `Result` tag.
    fn result(&mut self, result: GameResult) -> Control {
        let _ = result;
        Control::Continue
    }

    /// A fault, with its offset in the input. After `Continue` the reading resumes at the next token; `Skip` skips the rest of the game.
    fn error(&mut self, error: PgnError) -> Control {
        let _ = error;
        Control::Continue
    }

    /// The game is over, at its result, where the next game's tags begin, or at the end of the input; called for every game begun.
    fn end_game(&mut self) -> Self::Output;
}
