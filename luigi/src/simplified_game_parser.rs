//! The import: every game of a text as its tags and its raw movetext, in batches read on several threads.

use std::ops::ControlFlow;
use std::panic::resume_unwind;
use std::sync::mpsc::{Receiver, sync_channel};
use std::thread::JoinHandle;

use crate::dispatcher::{DispatchOptions, dispatch_chunks_while};
use crate::slicer::Game;
use crate::tags::{GameTags, read_game};

/// A game of an import: its tags, and its movetext as it is written.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SimplifiedGame {
    tags: GameTags,
    movetext: Vec<u8>,
}

impl SimplifiedGame {
    /// The tags; none for a game that has only moves.
    #[must_use]
    pub const fn tags(&self) -> &GameTags {
        &self.tags
    }

    /// The bytes after the last tag, up to the next game, but for the blanks before them: variations, comments and NAGs as they are.
    #[must_use]
    pub fn movetext(&self) -> &[u8] {
        &self.movetext
    }

    /// The tags and the movetext, taken.
    #[must_use]
    pub fn into_parts(self) -> (GameTags, Vec<u8>) {
        (self.tags, self.movetext)
    }
}

/// The games of one chunk of a text, in its order, and how many more it holds that cannot be read.
///
/// Iterating over a batch gives its games.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SimplifiedGameBatch {
    games: Vec<SimplifiedGame>,
    skipped: usize,
}

impl SimplifiedGameBatch {
    /// The games read; none when every game of the chunk was skipped.
    #[must_use]
    pub fn games(&self) -> &[SimplifiedGame] {
        &self.games
    }

    /// The games read, taken.
    #[must_use]
    pub fn into_games(self) -> Vec<SimplifiedGame> {
        self.games
    }

    /// How many games were skipped, a comment left open in each. [`extract_tags_in_games`](crate::extract_tags_in_games) says where.
    #[must_use]
    pub const fn skipped(&self) -> usize {
        self.skipped
    }

    /// The batch of the games of `chunk`.
    fn read(chunk: &[Game<'_>]) -> Self {
        let mut batch = SimplifiedGameBatch {
            games: Vec::with_capacity(chunk.len()),
            skipped: 0,
        };
        for game in chunk {
            match read_game(game) {
                Ok((tags, movetext)) => batch.games.push(SimplifiedGame {
                    tags,
                    movetext: movetext.to_vec(),
                }),
                Err(_) => batch.skipped += 1,
            }
        }
        batch
    }
}

impl IntoIterator for SimplifiedGameBatch {
    type Item = SimplifiedGame;
    type IntoIter = std::vec::IntoIter<SimplifiedGame>;

    fn into_iter(self) -> Self::IntoIter {
        self.games.into_iter()
    }
}

/// The batches of an import, as [`simplified_game_batches`] gives them.
///
/// Dropped before its end, it stops the import and waits for it: each thread finishes the chunk it reads, or the one it was about to take. The text given to the import is dropped by then. A panic of the import is not raised by the drop.
///
/// # Panics
///
/// `next` panics when a thread of the import did, with its panic, once the batches read are given: a program never takes an import cut short for a whole one.
#[derive(Debug)]
pub struct SimplifiedGameBatches {
    /// Where the batches come from, until the iterator is dropped.
    batches: Option<Receiver<SimplifiedGameBatch>>,
    /// The thread that runs the import, until its end is seen.
    import: Option<JoinHandle<()>>,
}

impl Iterator for SimplifiedGameBatches {
    type Item = SimplifiedGameBatch;

    fn next(&mut self) -> Option<SimplifiedGameBatch> {
        if let Some(Ok(batch)) = self.batches.as_ref().map(Receiver::recv) {
            return Some(batch);
        }
        if let Some(Err(payload)) = self.import.take().map(JoinHandle::join) {
            resume_unwind(payload);
        }
        None
    }
}

impl Drop for SimplifiedGameBatches {
    fn drop(&mut self) {
        // The threads see that nobody takes their batches, and end.
        drop(self.batches.take());
        if let Some(import) = self.import.take() {
            let _ = import.join();
        }
    }
}

/// Every game of `input` as its tags and its raw movetext, one batch per chunk of [`GameChunks`](crate::dispatcher::GameChunks), read on several threads.
///
/// It returns at once: the games are read in the background while the program stores the batches, at most two finished batches per thread waiting for it. A batch is a natural unit for a transaction. The batches come in any order, the games of each in that of the text. The games are the same whatever the options, those of [`PerGameSlices`](crate::slicer::PerGameSlices); one with a comment left open is counted by [`SimplifiedGameBatch::skipped`] and not given.
///
/// `input` is anything that owns bytes, such as a `Vec<u8>`, a [`PgnFile`](crate::PgnFile) or an `Arc<[u8]>`.
///
/// ```
/// use luigi::{dispatcher::DispatchOptions, simplified_game_batches};
///
/// let pgn = b"[Event \"A\"]\n\n1. e4 e5 *\n\n[Event \"B\"]\n\n1. d4 *\n";
/// let mut skipped = 0;
/// let mut movetexts = Vec::new();
/// for batch in simplified_game_batches(pgn.to_vec(), DispatchOptions::default()) {
///     skipped += batch.skipped();
///     movetexts.extend(batch.into_iter().map(|game| game.movetext().to_vec()));
/// }
/// assert_eq!(movetexts, [&b"1. e4 e5 *\n\n"[..], b"1. d4 *\n"]);
/// assert_eq!(skipped, 0);
/// ```
///
/// # Panics
///
/// When the system cannot start the thread that runs the import; one it cannot start later is a panic of the import, which the batches raise.
#[must_use]
pub fn simplified_game_batches<Input>(input: Input, options: DispatchOptions) -> SimplifiedGameBatches
where
    Input: AsRef<[u8]> + Send + 'static,
{
    let (sender, batches) = sync_channel(options.threads().get());
    let import = std::thread::spawn(move || {
        dispatch_chunks_while(input.as_ref(), options, |chunk| {
            match sender.send(SimplifiedGameBatch::read(chunk)) {
                Ok(()) => ControlFlow::Continue(()),
                Err(_) => ControlFlow::Break(()),
            }
        });
    });
    SimplifiedGameBatches {
        batches: Some(batches),
        import: Some(import),
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroUsize;
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::{SimplifiedGame, SimplifiedGameBatch, simplified_game_batches};
    use crate::dispatcher::DispatchOptions;

    /// One game a batch, on one thread: the batches come in the order of the text.
    fn one_by_one() -> DispatchOptions {
        DispatchOptions::default()
            .with_chunk_bytes(NonZeroUsize::MIN)
            .with_threads(NonZeroUsize::MIN)
    }

    /// The value of the first tag of each game, and its movetext.
    fn read(pgn: &[u8]) -> Vec<(String, String)> {
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
        simplified_game_batches(pgn.to_vec(), one_by_one())
            .flatten()
            .map(|game: SimplifiedGame| {
                let first = game.tags().pairs().first().map(|(_, value)| text(value));
                (first.unwrap_or_default(), text(game.movetext()))
            })
            .collect()
    }

    fn game(first_tag: &str, movetext: &str) -> (String, String) {
        (first_tag.to_owned(), movetext.to_owned())
    }

    #[test]
    fn each_game_has_its_tags_and_its_movetext() {
        assert_eq!(
            read(b"[Event \"A\"]\n\n1. e4 e5 *\n\n[Event \"B\"]\n\n1. d4 d5 *\n"),
            [game("A", "1. e4 e5 *\n\n"), game("B", "1. d4 d5 *\n")]
        );
        assert_eq!(read(b""), []);
    }

    #[test]
    fn a_comment_left_open_drops_its_game_alone_and_is_counted() {
        let pgn = b"[Event \"A\"]\n\n1. e4 { open\n\n[Event \"B\"]\n\n1. d4 *\n";
        assert_eq!(read(pgn), [game("B", "1. d4 *\n")]);
        let batches: Vec<SimplifiedGameBatch> = simplified_game_batches(pgn.to_vec(), one_by_one()).collect();
        let counts: Vec<(usize, usize)> = batches
            .iter()
            .map(|batch| (batch.games().len(), batch.skipped()))
            .collect();
        assert_eq!(counts, [(0, 1), (1, 0)]);
    }

    /// A forfeited game as some files write it, a comment, a blank line, the result; and a result written twice.
    #[test]
    fn a_result_after_a_blank_line_leaves_the_next_games_their_own_moves() {
        assert_eq!(
            read(b"[Event \"A\"]\n\n{ defaulted }\n\n0-1\n\n0-1\n\n[Event \"B\"]\n\n1. d4 *\n"),
            [game("A", "{ defaulted }\n\n0-1\n\n0-1\n\n"), game("B", "1. d4 *\n")]
        );
    }

    /// An input that panics when it is read, in the import's own thread.
    struct Unreadable;

    impl AsRef<[u8]> for Unreadable {
        fn as_ref(&self) -> &[u8] {
            panic!("unreadable input")
        }
    }

    #[test]
    fn a_panic_of_the_import_is_no_end_of_the_games() {
        let mut batches = simplified_game_batches(Unreadable, one_by_one());
        let payload = catch_unwind(AssertUnwindSafe(|| batches.next())).unwrap_err();
        assert_eq!(payload.downcast_ref::<&str>(), Some(&"unreadable input"));
        assert_eq!(batches.next(), None);
    }

    /// Bytes that say when they are given up.
    struct Watched {
        bytes: Vec<u8>,
        dropped: Arc<AtomicBool>,
    }

    impl AsRef<[u8]> for Watched {
        fn as_ref(&self) -> &[u8] {
            &self.bytes
        }
    }

    impl Drop for Watched {
        fn drop(&mut self) {
            self.dropped.store(true, Ordering::SeqCst);
        }
    }

    /// The import has given up the input when the drop of the iterator returns, most of the games unread: a mapped file may change from then on.
    #[test]
    fn an_import_dropped_early_has_stopped() {
        let dropped = Arc::new(AtomicBool::new(false));
        let input = Watched {
            bytes: b"[Event \"A\"]\n\n1. e4 *\n\n".repeat(10_000),
            dropped: Arc::clone(&dropped),
        };
        let mut batches = simplified_game_batches(input, one_by_one());
        assert!(batches.next().is_some());
        drop(batches);
        assert!(dropped.load(Ordering::SeqCst));
    }
}
