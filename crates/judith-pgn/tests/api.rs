//! The traits every program may rely on, checked at compile time: a change that loses one, a breaking change of the API, fails the build.

use judith::Position;
use judith_pgn::{Control, GameResult, Nag, PgnError, PgnErrorKind, Reader, Replay, ReplayError, ReplayHandler};

/// Compiles only for a type that threads can share and send, and that can be moved once pinned.
const fn is_send_sync_and_unpin<T: Send + Sync + Unpin>() {}

/// Compiles only for a type copied by assignment.
const fn is_copy<T: Copy>() {}

/// A handler with the three traits, so that a [`Replay`] over it lacks one only by its own fields.
struct Handler;

impl ReplayHandler<'_> for Handler {
    type Output = ();

    fn end_game(&mut self, _position: &Position, _result: Option<GameResult>) {}
}

#[test]
fn every_public_type_is_send_sync_and_unpin() {
    is_send_sync_and_unpin::<Control>();
    is_send_sync_and_unpin::<GameResult>();
    is_send_sync_and_unpin::<Nag>();
    is_send_sync_and_unpin::<PgnError>();
    is_send_sync_and_unpin::<PgnErrorKind>();
    is_send_sync_and_unpin::<Reader<'_>>();
    is_send_sync_and_unpin::<Replay<'_, Handler>>();
    is_send_sync_and_unpin::<ReplayError>();
}

#[test]
fn every_type_but_the_reader_and_the_replayer_is_copy() {
    is_copy::<Control>();
    is_copy::<GameResult>();
    is_copy::<Nag>();
    is_copy::<PgnError>();
    is_copy::<PgnErrorKind>();
    is_copy::<ReplayError>();
}
