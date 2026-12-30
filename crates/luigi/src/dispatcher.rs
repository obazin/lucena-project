//! The games of a PGN text handed to worker threads, in chunks of whole games.
//!
//! The workers take the next chunk from one [`PerGameSlices`](crate::slicer::PerGameSlices) in turn, so finding the boundaries, the fast part, runs beside the callbacks, and the games are the same whatever the size of a chunk or the number of threads. The text is a `&[u8]`: reading it is the program's choice. Chunks complete in any order.

use std::iter::Peekable;
use std::num::NonZeroUsize;
use std::ops::ControlFlow;
use std::panic::resume_unwind;
use std::sync::Mutex;

use crate::slicer::{Game, Games};

/// The most worker threads a dispatch starts, whatever is asked: past it a machine gains nothing, and may refuse to start them.
const MOST_THREADS: usize = 256;

/// The most games of a chunk, whatever their size: a game takes more memory to hand over than a text of a few bytes does, and an ordinary game is long enough for the bytes to count first.
const MOST_GAMES: usize = 16_384;

/// How a text is spread across threads: by default, chunks of 4 MB on as many threads as the machine runs at once, 8 at most.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DispatchOptions {
    chunk_bytes: NonZeroUsize,
    threads: NonZeroUsize,
}

impl Default for DispatchOptions {
    fn default() -> Self {
        const CHUNK_BYTES: NonZeroUsize = NonZeroUsize::MIN.saturating_add(4 * 1024 * 1024 - 1);
        const THREADS: NonZeroUsize = NonZeroUsize::MIN.saturating_add(7);
        DispatchOptions {
            chunk_bytes: CHUNK_BYTES,
            threads: std::thread::available_parallelism().map_or(NonZeroUsize::MIN, |threads| threads.min(THREADS)),
        }
    }
}

impl DispatchOptions {
    /// These options with chunks of at most `chunk_bytes`, but for a longer game, which is a chunk of its own.
    #[must_use]
    pub const fn with_chunk_bytes(self, chunk_bytes: NonZeroUsize) -> Self {
        DispatchOptions { chunk_bytes, ..self }
    }

    /// These options with `threads` worker threads, 256 at most.
    #[must_use]
    pub fn with_threads(self, threads: NonZeroUsize) -> Self {
        const MOST: NonZeroUsize = NonZeroUsize::MIN.saturating_add(MOST_THREADS - 1);
        DispatchOptions {
            threads: threads.min(MOST),
            ..self
        }
    }

    /// The most bytes of a chunk of several games.
    #[must_use]
    pub const fn chunk_bytes(&self) -> NonZeroUsize {
        self.chunk_bytes
    }

    /// The number of worker threads.
    #[must_use]
    pub const fn threads(&self) -> NonZeroUsize {
        self.threads
    }
}

/// The games of a text in chunks of consecutive games, one at least in each and 16,384 at most: a game is never split.
///
/// For a program that spreads the work in its own way; [`dispatch_chunks`] hands them to threads.
///
/// ```
/// use std::num::NonZeroUsize;
///
/// use luigi::dispatcher::GameChunks;
///
/// let pgn = b"[Event \"A\"]\n\n*\n[Event \"B\"]\n\n*\n[Event \"C\"]\n\n*\n";
/// let sizes = |chunk_bytes| -> Vec<usize> {
///     GameChunks::new(pgn, chunk_bytes).map(|games| games.len()).collect()
/// };
/// assert_eq!(sizes(NonZeroUsize::MIN), [1, 1, 1]);
/// assert_eq!(sizes(NonZeroUsize::MAX), [3]);
/// ```
#[derive(Clone, Debug)]
pub struct GameChunks<'input> {
    chunks: Chunks<'input>,
}

impl<'input> GameChunks<'input> {
    /// The games of `input` in chunks of at most `chunk_bytes`, but for a longer game, which is a chunk of its own.
    #[must_use]
    pub fn new(input: &'input [u8], chunk_bytes: NonZeroUsize) -> Self {
        GameChunks {
            chunks: Chunks::new(input, chunk_bytes),
        }
    }
}

impl<'input> Iterator for GameChunks<'input> {
    type Item = Vec<&'input [u8]>;

    fn next(&mut self) -> Option<Vec<&'input [u8]>> {
        self.chunks.next().map(|chunk| slices(&chunk))
    }
}

/// The bytes of each game of `chunk`.
fn slices<'input>(chunk: &[Game<'input>]) -> Vec<&'input [u8]> {
    chunk.iter().map(Game::slice).collect()
}

/// The chunks of [`GameChunks`], each game in its text.
#[derive(Clone, Debug)]
struct Chunks<'input> {
    games: Peekable<Games<'input>>,
    chunk_bytes: usize,
}

impl<'input> Chunks<'input> {
    fn new(input: &'input [u8], chunk_bytes: NonZeroUsize) -> Self {
        Chunks {
            games: Games::new(input).peekable(),
            chunk_bytes: chunk_bytes.get(),
        }
    }
}

impl<'input> Iterator for Chunks<'input> {
    type Item = Vec<Game<'input>>;

    fn next(&mut self) -> Option<Vec<Game<'input>>> {
        let first = self.games.next()?;
        let mut left = self.chunk_bytes.saturating_sub(first.slice().len());
        let mut chunk = vec![first];
        while chunk.len() < MOST_GAMES
            && let Some(game) = self.games.next_if(|game| game.slice().len() <= left)
        {
            left -= game.slice().len();
            chunk.push(game);
        }
        Some(chunk)
    }
}

/// Calls `on_chunk` once for each chunk of [`GameChunks`], from several threads, and returns when every chunk is done. What the slices are of a damaged text, [`PerGameSlices`](crate::slicer::PerGameSlices) says.
///
/// # Panics
///
/// When `on_chunk` panics, with its panic: the other threads first finish the chunks left. When the system cannot start a thread.
pub fn dispatch_chunks<OnChunk>(input: &[u8], options: DispatchOptions, on_chunk: OnChunk)
where
    OnChunk: Fn(&[&[u8]]) + Send + Sync,
{
    dispatch_chunks_while(input, options, |chunk| {
        on_chunk(&slices(chunk));
        ControlFlow::Continue(())
    });
}

/// Calls `on_game` once for each game of [`PerGameSlices`](crate::slicer::PerGameSlices), from several threads, and returns when every game is done.
///
/// [`dispatch_chunks`] serves a program that keeps something from one game to the next.
///
/// # Panics
///
/// When `on_game` panics or the system cannot start a thread, as [`dispatch_chunks`] does.
pub fn dispatch<OnGame>(input: &[u8], options: DispatchOptions, on_game: OnGame)
where
    OnGame: Fn(&[u8]) + Send + Sync,
{
    dispatch_chunks(input, options, |chunk| {
        for game in chunk {
            on_game(game);
        }
    });
}

/// Calls `on_chunk` as [`dispatch_chunks`] does, each game in its text, each thread taking chunks until it answers `Break`.
pub(crate) fn dispatch_chunks_while<OnChunk>(input: &[u8], options: DispatchOptions, on_chunk: OnChunk)
where
    OnChunk: Fn(&[Game<'_>]) -> ControlFlow<()> + Send + Sync,
{
    let chunks = Mutex::new(Chunks::new(input, options.chunk_bytes));
    let work = || {
        // The lock is held to find the chunk, never to read it. It is poisoned only when finding one panicked, which leaves nothing to take.
        while let Some(chunk) = chunks.lock().ok().and_then(|mut chunks| chunks.next()) {
            if on_chunk(&chunk).is_break() {
                break;
            }
        }
    };
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..options.threads.get()).map(|_| scope.spawn(work)).collect();
        let mut panic = None;
        for worker in workers {
            if let Err(payload) = worker.join() {
                panic.get_or_insert(payload);
            }
        }
        if let Some(payload) = panic {
            resume_unwind(payload);
        }
    });
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::num::NonZeroUsize;
    use std::ops::ControlFlow;
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Condvar, Mutex};
    use std::time::Duration;

    use super::{DispatchOptions, GameChunks, dispatch, dispatch_chunks, dispatch_chunks_while};

    fn number(value: usize) -> NonZeroUsize {
        NonZeroUsize::new(value).unwrap()
    }

    fn options(chunk_bytes: usize, threads: usize) -> DispatchOptions {
        DispatchOptions::default()
            .with_chunk_bytes(number(chunk_bytes))
            .with_threads(number(threads))
    }

    fn games(count: usize) -> Vec<String> {
        (0..count)
            .map(|index| format!("[Event \"G{index}\"]\n[White \"W{index}\"]\n\n1. e4 e5 *\n\n"))
            .collect()
    }

    #[test]
    fn a_chunk_holds_as_many_games_as_fit() {
        let games = games(9);
        let input = games.concat();
        let length = games[0].len();
        let sizes = |chunk_bytes: usize| -> Vec<usize> {
            GameChunks::new(input.as_bytes(), number(chunk_bytes))
                .map(|chunk| chunk.len())
                .collect()
        };
        assert_eq!(sizes(1), [1; 9]);
        assert_eq!(sizes(length), [1; 9]);
        assert_eq!(sizes(4 * length), [4, 4, 1]);
        assert_eq!(sizes(4 * length + 1), [4, 4, 1]);
        assert_eq!(sizes(usize::MAX), [9]);
    }

    /// Games of a few bytes take more memory to hand over than their text: their number bounds a chunk too.
    #[test]
    fn a_chunk_holds_a_bounded_number_of_games() {
        let input = "e4 *\n\n".repeat(20_000);
        let sizes: Vec<usize> = GameChunks::new(input.as_bytes(), number(usize::MAX))
            .map(|chunk| chunk.len())
            .collect();
        assert_eq!(sizes, [16_384, 3_616]);
    }

    #[test]
    fn a_game_longer_than_a_chunk_is_not_split() {
        let long = format!("[Event \"Long\"]\n\n{}*\n", "1. e4 ".repeat(1000));
        let input = format!("{0}{long}{0}", "[Event \"Short\"]\n\n*\n");
        let chunks: Vec<Vec<&[u8]>> = GameChunks::new(input.as_bytes(), number(100)).collect();
        assert_eq!(chunks.len(), 3);
        assert_eq!(chunks[1], [long.as_bytes()]);
    }

    #[test]
    fn every_game_is_given_once_as_it_is() {
        let games = games(50);
        for (chunk_bytes, threads) in [(1, 1), (128, 4), (usize::MAX, 2)] {
            let given = Mutex::new(Vec::new());
            dispatch(games.concat().as_bytes(), options(chunk_bytes, threads), |game| {
                given.lock().unwrap().push(String::from_utf8(game.to_vec()).unwrap());
            });
            let mut given = given.into_inner().unwrap();
            given.sort();
            let mut expected = games.clone();
            expected.sort();
            assert_eq!(given, expected);
        }
    }

    #[test]
    fn a_text_without_a_game_calls_nothing() {
        dispatch(b"", DispatchOptions::default(), |_| panic!("no game to give"));
    }

    /// However many threads are asked, a bounded number starts.
    #[test]
    fn the_number_of_threads_is_bounded() {
        assert_eq!(options(1, usize::MAX).threads().get(), 256);
        let given = AtomicUsize::new(0);
        dispatch(games(3).concat().as_bytes(), options(1, usize::MAX), |_| {
            given.fetch_add(1, Ordering::Relaxed);
        });
        assert_eq!(given.into_inner(), 3);
    }

    #[test]
    fn a_panic_of_the_callback_comes_back_as_it_was() {
        let payload = catch_unwind(AssertUnwindSafe(|| {
            dispatch_chunks(games(3).concat().as_bytes(), options(1, 2), |_| {
                panic!("from the callback")
            });
        }))
        .unwrap_err();
        assert_eq!(payload.downcast_ref::<&str>(), Some(&"from the callback"));
    }

    #[test]
    fn a_thread_that_breaks_takes_no_more() {
        let given = AtomicUsize::new(0);
        dispatch_chunks_while(games(50).concat().as_bytes(), options(1, 3), |_| {
            given.fetch_add(1, Ordering::Relaxed);
            ControlFlow::Break(())
        });
        assert!(given.into_inner() <= 3);
    }

    /// Two calls overlap on two threads: each waits for another thread's, so that one thread alone, which may otherwise do all the work before the others start, never passes. The grace period only keeps a failure from hanging.
    #[test]
    fn the_callbacks_run_on_several_threads() {
        const GRACE: Duration = Duration::from_secs(30);
        let seen = Mutex::new((HashSet::new(), false));
        let arrived = Condvar::new();
        dispatch(games(50).concat().as_bytes(), options(1, 4), |_| {
            let mut state = seen.lock().unwrap();
            state.0.insert(std::thread::current().id());
            arrived.notify_all();
            let (mut state, timeout) = arrived
                .wait_timeout_while(state, GRACE, |(threads, gave_up)| threads.len() < 2 && !*gave_up)
                .unwrap();
            state.1 |= timeout.timed_out();
        });
        assert!(seen.into_inner().unwrap().0.len() >= 2);
    }
}
