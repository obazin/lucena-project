//! Internal `edwards::Visitor` impl collecting raw tag pairs and
//! no-oping every movetext callback. Reached only via
//! [`super::extract_tags_in_game`] / [`super::extract_tags_in_games`].
//!
//! Cannot produce a per-game rejection: tag bytes are copied verbatim
//! with no validation. The only failure is a comment left open, mapped to
//! [`crate::Error::Tokeniser`].

use super::types::GameTags;
use crate::error::{Error, Result};
use edwards::{Control, PgnError, PgnErrorKind, Visitor};

/// One game's tags, and where the game starts.
pub(crate) struct LocatedTags {
    /// The offset of the `[` opening the game's first tag, or `None` for a
    /// game without tags.
    pub(crate) start: Option<usize>,
    /// The tags, or why the game cannot be read.
    pub(crate) tags: Result<GameTags>,
}

/// Visitor producing one [`LocatedTags`] per game.
pub(super) struct GameTagsVisitor<'input> {
    /// The bytes the reader reads, to locate its tags in.
    input: &'input [u8],
    start: Option<usize>,
    tags: Vec<(Vec<u8>, Vec<u8>)>,
    failure: Option<Error>,
}

impl<'input> GameTagsVisitor<'input> {
    /// A visitor of the games of `input`.
    pub(super) fn new(input: &'input [u8]) -> Self {
        Self {
            input,
            start: None,
            tags: Vec::new(),
            failure: None,
        }
    }

    /// Records the tag whose name or value holds `offset` as the game's start,
    /// unless an earlier one is.
    fn locate(&mut self, offset: usize) {
        if self.start.is_none() {
            self.start = self
                .input
                .get(..=offset)
                .and_then(|before| before.iter().rposition(|&byte| byte == b'['));
        }
    }
}

impl<'input> Visitor<'input> for GameTagsVisitor<'input> {
    type Output = LocatedTags;

    fn tag(&mut self, name: &'input [u8], value: &'input [u8]) -> Control {
        // `name` is a slice of `input`.
        self.locate(name.as_ptr().addr() - self.input.as_ptr().addr());
        self.tags.push((name.to_vec(), value.to_vec()));
        Control::Continue
    }

    fn error(&mut self, error: PgnError) -> Control {
        match error.kind() {
            PgnErrorKind::MalformedTag | PgnErrorKind::UnterminatedTagValue => {
                self.locate(error.offset());
                Control::Continue
            }
            PgnErrorKind::UnterminatedComment => {
                self.failure = Some(Error::Tokeniser(error.to_string()));
                Control::Stop
            }
            _ => Control::Continue,
        }
    }

    fn end_game(&mut self) -> LocatedTags {
        let tags = std::mem::take(&mut self.tags);
        LocatedTags {
            start: self.start.take(),
            tags: match self.failure.take() {
                Some(failure) => Err(failure),
                None => Ok(GameTags { tags }),
            },
        }
    }
}
