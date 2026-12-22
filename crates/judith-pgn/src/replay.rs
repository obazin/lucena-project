//! The replayer: a game's main line turned into judith's moves and positions, as the reader reads it.

use core::error::Error;
use core::fmt::{self, Display, Formatter};

use judith::{Move, Position, San};

use crate::{Control, GameResult, PgnError, PgnErrorKind, Visitor};

/// What a program does with the games a [`Replay`] plays through.
///
/// For each game, [`Replay`] calls, in the order of the input: [`tag`](ReplayHandler::tag) for each tag pair, [`chess_move`](ReplayHandler::chess_move) for each move of the main line with the position before it, [`error`](ReplayHandler::error) wherever a fault is found, and [`end_game`](ReplayHandler::end_game) with the position the main line reached and the result, whose value [`Reader::read_game`](crate::Reader::read_game) returns. Variations are skipped, never seen. Every method but `end_game` has a default that does nothing and continues.
pub trait ReplayHandler<'input> {
    /// What the handler makes of a game.
    type Output;

    /// A tag pair, as [`Visitor::tag`] gives it: its name and its raw value. `Stop` ends the game; `Skip` is `Continue`.
    fn tag(&mut self, name: &'input [u8], value: &'input [u8]) -> Control {
        let _ = (name, value);
        Control::Continue
    }

    /// A move of the main line, legal in `position`, the position before it, with the SAN it was read from. The move is played whatever the answer; `Stop` then ends the game, `Skip` is `Continue`.
    fn chess_move(&mut self, position: &Position, chess_move: Move, san: San) -> Control {
        let _ = (position, chess_move, san);
        Control::Continue
    }

    /// A fault, the reader's or the replayer's. A word the reader refuses as SAN loses a move of the main line, whose rest is then not played, as after a move that converts to none or several. After a fault of the reader, the answer is the reader's to follow, as from [`Visitor::error`]: `Skip` skips the rest of the game. After one of the replayer's, `Skip` and `Stop` end the game.
    fn error(&mut self, error: ReplayError) -> Control {
        let _ = error;
        Control::Continue
    }

    /// The game is over: `position` is where its main line ended, `result` the result that ended it, `None` when it ended otherwise. Called for every game begun.
    fn end_game(&mut self, position: &Position, result: Option<GameResult>) -> Self::Output;
}

/// A visitor that replays each game's main line for a [`ReplayHandler`]: each SAN converted to its move with [`San::to_move_lenient`] (decision 0008) and played, from the starting position.
///
/// It keeps the position of the game it reads, a `Copy` value, and allocates nothing. A move that converts to a legal move only is played, so the positions handed out are those of the rules.
#[derive(Clone, Debug)]
pub struct Replay<Handler> {
    handler: Handler,
    position: Position,
    main_line_broken: bool,
    result: Option<GameResult>,
}

impl<Handler> Replay<Handler> {
    /// A replayer handing each game to `handler`.
    #[must_use]
    pub const fn new(handler: Handler) -> Replay<Handler> {
        Replay {
            handler,
            position: Position::starting(),
            main_line_broken: false,
            result: None,
        }
    }

    /// The handler.
    #[must_use]
    pub const fn handler(&self) -> &Handler {
        &self.handler
    }

    /// The handler, the replayer given up.
    #[must_use]
    pub fn into_handler(self) -> Handler {
        self.handler
    }
}

impl<'input, Handler: ReplayHandler<'input>> Visitor<'input> for Replay<Handler> {
    type Output = Handler::Output;

    fn begin_tags(&mut self) -> Control {
        self.position = Position::starting();
        self.main_line_broken = false;
        self.result = None;
        Control::Continue
    }

    fn tag(&mut self, name: &'input [u8], value: &'input [u8]) -> Control {
        self.handler.tag(name, value)
    }

    fn san(&mut self, san: San, _token: &'input [u8]) -> Control {
        if self.main_line_broken {
            return Control::Continue;
        }
        let Ok(chess_move) = san.to_move_lenient(&self.position) else {
            self.main_line_broken = true;
            return Control::Continue;
        };
        let control = self.handler.chess_move(&self.position, chess_move, san);
        self.position = self.position.play_unchecked(chess_move);
        control
    }

    fn begin_variation(&mut self) -> Control {
        // Variations are never replayed: the main line goes on after them.
        Control::Skip
    }

    fn result(&mut self, result: GameResult) -> Control {
        self.result = Some(result);
        Control::Continue
    }

    /// Passes the reader's fault on. A word refused as SAN loses a move of the main line, since the reader reports nothing in the variations skipped: the moves after it, played for the wrong side, are not converted.
    fn error(&mut self, error: PgnError) -> Control {
        if matches!(error.kind(), PgnErrorKind::InvalidSan(_)) {
            self.main_line_broken = true;
        }
        self.handler.error(ReplayError::Pgn(error))
    }

    fn end_game(&mut self) -> Handler::Output {
        self.handler.end_game(&self.position, self.result)
    }
}

/// A fault met while replaying a game: the reader's, or a game the replayer cannot play through.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[non_exhaustive]
pub enum ReplayError {
    /// A fault of the reader, passed on as it is.
    Pgn(PgnError),
}

impl Display for ReplayError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            ReplayError::Pgn(error) => error.fmt(formatter),
        }
    }
}

impl Error for ReplayError {
    /// The reader's fault.
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            ReplayError::Pgn(error) => Some(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use core::error::Error;

    use crate::{PgnError, PgnErrorKind};

    use super::ReplayError;

    /// A fault of the reader is written as the reader writes it, and is the source.
    #[test]
    fn a_reader_fault_is_written_as_it_is() {
        let fault = PgnError::new(12, PgnErrorKind::MalformedTag);
        let error = ReplayError::Pgn(fault);
        assert_eq!(error.to_string(), "malformed tag at byte 12");
        assert_eq!(error.source().map(ToString::to_string), Some(fault.to_string()));
    }
}
