//! The replayer: a game's main line turned into lucena's moves and positions, as the reader reads it.

use core::error::Error;
use core::fmt::{self, Display, Formatter};

use lucena::{FenError, Move, Position, San, SanError};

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

    /// The game is over: `position` is where its main line ended, the starting position when its `Variant` or `FEN` tag was refused, `result` the result that ended it, `None` when it ended otherwise. Called for every game begun.
    fn end_game(&mut self, position: &Position, result: Option<GameResult>) -> Self::Output;
}

/// A visitor that replays each game's main line for a [`ReplayHandler`]: each SAN converted to its move with [`San::to_move_lenient`] (decision 0008) and played, from the position of the game's `FEN` tag when it has one, read by [`Position::from_fen_lenient`], else from the starting position. The `SetUp` tag is not read: a `FEN` tag is enough.
///
/// It keeps the position of the game it reads, a `Copy` value, and allocates nothing. A move that converts to a legal move only is played, so the positions handed out are those of the rules.
///
/// ```
/// use lucena::{Move, Position, San};
/// use lucena_pgn::{Control, GameResult, Reader, Replay, ReplayHandler};
///
/// /// How many moves each game's main line holds, the FEN it ends on, and its result.
/// #[derive(Default)]
/// struct Ending {
///     moves: usize,
/// }
///
/// impl ReplayHandler<'_> for Ending {
///     type Output = (usize, String, Option<GameResult>);
///
///     fn chess_move(&mut self, _position: &Position, _chess_move: Move, _san: San) -> Control {
///         self.moves += 1;
///         Control::Continue
///     }
///
///     fn end_game(&mut self, position: &Position, result: Option<GameResult>) -> Self::Output {
///         (core::mem::take(&mut self.moves), position.fen().to_string(), result)
///     }
/// }
///
/// let pgn = b"[Event \"Casual\"]\n\n1. e4 e5 2. Qh5 Nc6 (2... g6) 3. Bc4 Nf6?? 4. Qxf7# 1-0\n";
/// let mut reader = Reader::new(pgn);
/// let mut replay = Replay::new(Ending::default());
/// let mate = String::from("r1bqkb1r/pppp1Qpp/2n2n2/4p3/2B1P3/8/PPPP1PPP/RNB1K1NR b KQkq - 0 4");
/// assert_eq!(reader.read_game(&mut replay), Some((7, mate, Some(GameResult::WhiteWins))));
/// assert_eq!(reader.read_game(&mut replay), None);
/// ```
#[derive(Clone, Debug)]
pub struct Replay<'input, Handler> {
    handler: Handler,
    /// The value of the game's last `FEN` tag, read when its movetext begins.
    fen: Option<&'input [u8]>,
    /// Whether a `Variant` tag names a game other than standard chess.
    variant_refused: bool,
    stage: Stage,
    position: Position,
    /// The number of main-line moves read, the one being converted included.
    ply: u32,
    result: Option<GameResult>,
}

/// Where the replayer is in a game.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stage {
    /// Among the tags: the position the main line starts from is not set yet.
    Tags,
    /// Among the tags, the handler having stopped the game: the tags after are read for the start position and handed to no one, and the movetext is not read.
    StoppedAmongTags,
    /// In the movetext, each main-line move converted and played.
    MainLine,
    /// In the movetext, a move of the main line lost or not played, or the game refused: no move is converted.
    MainLineBroken,
}

impl<Handler> Replay<'_, Handler> {
    /// A replayer handing each game to `handler`.
    #[must_use]
    pub const fn new(handler: Handler) -> Self {
        Replay {
            handler,
            fen: None,
            variant_refused: false,
            stage: Stage::Tags,
            position: Position::starting(),
            ply: 0,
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

    /// The position the game's main line starts from, its tags read: its `FEN` tag's, else the starting position; a fault when its `Variant` tag names another game or lucena refuses its `FEN` tag.
    fn start(&self) -> Result<Position, ReplayError> {
        if self.variant_refused {
            return Err(ReplayError::Variant);
        }
        let Some(fen) = self.fen else {
            return Ok(Position::starting());
        };
        let fen = core::str::from_utf8(fen).map_err(|_| ReplayError::FenNotUtf8)?;
        Position::from_fen_lenient(fen).map_err(ReplayError::Fen)
    }

    /// What the reader is told after the handler stops the game among its tags, or skips its rest: to read on, the stop held until the movetext begins, so that the `FEN` and `Variant` tags after it still set the position `end_game` gets.
    fn hold_stop(&mut self) -> Control {
        self.stage = Stage::StoppedAmongTags;
        Control::Continue
    }
}

impl<'input, Handler: ReplayHandler<'input>> Visitor<'input> for Replay<'input, Handler> {
    type Output = Handler::Output;

    fn begin_tags(&mut self) -> Control {
        self.fen = None;
        self.variant_refused = false;
        self.stage = Stage::Tags;
        self.position = Position::starting();
        self.ply = 0;
        self.result = None;
        Control::Continue
    }

    fn tag(&mut self, name: &'input [u8], value: &'input [u8]) -> Control {
        match name {
            b"FEN" => self.fen = Some(value),
            b"Variant" => self.variant_refused |= !is_standard_chess(value),
            _ => {}
        }
        if self.stage == Stage::StoppedAmongTags {
            return Control::Continue;
        }
        match self.handler.tag(name, value) {
            Control::Continue | Control::Skip => Control::Continue,
            Control::Stop => self.hold_stop(),
        }
    }

    /// Sets the position the main line starts from, every tag read. A variant or a `FEN` tag it cannot play from is a fault: no move is played, and the result is read when the handler continues.
    fn begin_movetext(&mut self) -> Control {
        if self.stage == Stage::StoppedAmongTags {
            return Control::Stop;
        }
        match self.start() {
            Ok(position) => {
                self.stage = Stage::MainLine;
                self.position = position;
                Control::Continue
            }
            Err(error) => {
                self.stage = Stage::MainLineBroken;
                match self.handler.error(error) {
                    Control::Continue => Control::Continue,
                    Control::Skip | Control::Stop => Control::Stop,
                }
            }
        }
    }

    fn san(&mut self, san: San, _token: &'input [u8]) -> Control {
        if self.stage != Stage::MainLine {
            return Control::Continue;
        }
        self.ply = self.ply.saturating_add(1);
        let chess_move = match san.to_move_lenient(&self.position) {
            Ok(chess_move) => chess_move,
            Err(error) => {
                self.stage = Stage::MainLineBroken;
                let ply = self.ply;
                return match self.handler.error(ReplayError::Move { ply, error }) {
                    Control::Continue => Control::Continue,
                    Control::Skip | Control::Stop => Control::Stop,
                };
            }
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
        match self.stage {
            Stage::StoppedAmongTags => Control::Continue,
            Stage::Tags => match self.handler.error(ReplayError::Pgn(error)) {
                Control::Continue => Control::Continue,
                Control::Skip | Control::Stop => self.hold_stop(),
            },
            Stage::MainLine | Stage::MainLineBroken => {
                if matches!(error.kind(), PgnErrorKind::InvalidSan(_)) {
                    self.stage = Stage::MainLineBroken;
                }
                self.handler.error(ReplayError::Pgn(error))
            }
        }
    }

    /// Hands the handler the position reached; a game ended before its movetext, the handler stopping it among its tags, ends on the position it would have started from.
    fn end_game(&mut self) -> Handler::Output {
        if matches!(self.stage, Stage::Tags | Stage::StoppedAmongTags)
            && let Ok(position) = self.start()
        {
            self.position = position;
        }
        self.handler.end_game(&self.position, self.result)
    }
}

/// Whether the value of a `Variant` tag names standard chess: empty, or one of the names exporting programs give it, in any case. The PGN standard defines no such tag.
fn is_standard_chess(variant: &[u8]) -> bool {
    const NAMES: [&[u8]; 4] = [b"Standard", b"Chess", b"Normal", b"From Position"];
    variant.is_empty() || NAMES.iter().any(|name| variant.eq_ignore_ascii_case(name))
}

/// A fault met while replaying a game: the reader's, or a game the replayer cannot play through.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[non_exhaustive]
pub enum ReplayError {
    /// A fault of the reader, passed on as it is.
    Pgn(PgnError),
    /// A `FEN` tag lucena refuses, as [`Position::from_fen_lenient`] reads it: its error says why, and is the error's [`source`](Error::source). No move is played.
    Fen(FenError),
    /// A `FEN` tag whose bytes are not UTF-8, which no FEN is. No move is played.
    FenNotUtf8,
    /// A `Variant` tag naming a game other than standard chess (decision 0001): anything but an empty value or `Standard`, `Chess`, `Normal` or `From Position`, in any case; one such tag is enough, whatever the others say. No move is played.
    Variant,
    /// A move of the main line that converts to no legal move of its position, or to several ([`San::to_move_lenient`]): `ply` counts the main line's moves from 1 at the movetext's first, and lucena's error, the error's [`source`](Error::source), says which. The rest of the main line is not played; the result is still read when the handler continues.
    Move {
        /// The move's place in the main line, 1 for the movetext's first move.
        ply: u32,
        /// Whether no legal move matches the SAN, or several do.
        error: SanError,
    },
}

impl Display for ReplayError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            ReplayError::Pgn(error) => error.fmt(formatter),
            ReplayError::Fen(error) => write!(formatter, "FEN tag refused ({error})"),
            ReplayError::FenNotUtf8 => formatter.write_str("FEN tag not UTF-8"),
            ReplayError::Variant => formatter.write_str("Variant tag naming a game other than standard chess"),
            ReplayError::Move { ply, error } => write!(formatter, "move at ply {ply} not played ({error})"),
        }
    }
}

impl Error for ReplayError {
    /// The reader's fault, or lucena's error for a `FEN` tag or a move it refuses.
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            ReplayError::Pgn(error) => Some(error),
            ReplayError::Fen(error) => Some(error),
            ReplayError::Move { error, .. } => Some(error),
            ReplayError::FenNotUtf8 | ReplayError::Variant => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use core::error::Error;

    use lucena::{FenError, FenSyntaxError, SanError};

    use crate::{PgnError, PgnErrorKind};

    use super::{ReplayError, is_standard_chess};

    /// A fault of the reader is written as the reader writes it, and is the source.
    #[test]
    fn a_reader_fault_is_written_as_it_is() {
        let fault = PgnError::new(12, PgnErrorKind::MalformedTag);
        let error = ReplayError::Pgn(fault);
        assert_eq!(error.to_string(), "malformed tag at byte 12");
        assert_eq!(error.source().map(ToString::to_string), Some(fault.to_string()));
    }

    /// A `FEN` tag lucena refuses carries lucena's error, its source and part of its text; the other faults have no source.
    #[test]
    fn a_refused_fen_tag_has_lucenas_error_as_its_source() {
        let refused = FenError::Syntax(FenSyntaxError::SideToMove);
        let error = ReplayError::Fen(refused);
        assert_eq!(error.to_string(), format!("FEN tag refused ({refused})"));
        assert_eq!(error.source().map(ToString::to_string), Some(refused.to_string()));
        assert_eq!(ReplayError::FenNotUtf8.to_string(), "FEN tag not UTF-8");
        assert_eq!(
            ReplayError::Variant.to_string(),
            "Variant tag naming a game other than standard chess"
        );
        assert!(ReplayError::FenNotUtf8.source().is_none());
        assert!(ReplayError::Variant.source().is_none());
    }

    /// A move not played names its ply and carries lucena's error, its source and part of its text.
    #[test]
    fn a_move_not_played_has_lucenas_error_as_its_source() {
        let error = ReplayError::Move {
            ply: 7,
            error: SanError::Ambiguous,
        };
        assert_eq!(
            error.to_string(),
            format!("move at ply 7 not played ({})", SanError::Ambiguous)
        );
        assert_eq!(
            error.source().map(ToString::to_string),
            Some(SanError::Ambiguous.to_string())
        );
    }

    /// The names of standard chess, in any case, and an empty value; nothing else, nor a name with spaces around it.
    #[test]
    fn standard_chess_is_named_four_ways() {
        for name in [
            &b""[..],
            b"Standard",
            b"standard",
            b"CHESS",
            b"Normal",
            b"From Position",
            b"from position",
        ] {
            assert!(is_standard_chess(name), "{}", name.escape_ascii());
        }
        for name in [
            &b"Chess960"[..],
            b"Crazyhouse",
            b"Fischerandom",
            b" Standard",
            b"Standard ",
            b"From  Position",
        ] {
            assert!(!is_standard_chess(name), "{}", name.escape_ascii());
        }
    }
}
