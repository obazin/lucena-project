//! The games of a PGN text read by several threads, each game once, as one reader reads them from the start of the text to its end.
//!
//! Where a game starts depends on all the text before it, so a chunk starts where a game is guessed to: from a line that opens a tag, the reader reads one game, and the next one starts the chunk. A guess is then checked: the reader of the chunk before must stop exactly there. Where it does not, it goes on, and reads the chunk again in place of the wrong one. Two readers between the same two games read the same from there on, wherever each started: what a reader keeps beside its place is a reading of the line it is on, which the other makes again.
//!
//! A guess is made only at a line where the reader ends whatever is open, a comment or a tag's value, so that no chunk reads far past its end.

use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::atomic::{AtomicUsize, Ordering};

use edwards::{Control, Reader, Visitor};

use crate::dispatcher::DispatchOptions;

/// A reader of the text from `base` on, between two games.
#[derive(Clone, Debug)]
struct Place<'input> {
    base: usize,
    reader: Reader<'input>,
}

impl<'input> Place<'input> {
    fn new(input: &'input [u8], base: usize) -> Self {
        Place {
            base,
            reader: Reader::new(input.get(base..).unwrap_or_default()),
        }
    }

    /// Where the next game starts in the whole text.
    fn offset(&self) -> usize {
        self.base + self.reader.offset()
    }
}

/// The games of a chunk, read one after the other with a visitor.
#[derive(Debug)]
pub struct ChunkGames<'input> {
    input: &'input [u8],
    place: Place<'input>,
    /// The last game read.
    last: Option<LastGame<'input>>,
    /// Where the next game starts.
    next: usize,
    /// Where the next chunk starts.
    end: usize,
}

#[derive(Debug)]
struct LastGame<'input> {
    /// The reader as it stood before the game.
    before: Reader<'input>,
    movetext: &'input [u8],
}

impl<'input> ChunkGames<'input> {
    fn new(input: &'input [u8], place: Place<'input>, end: usize) -> Self {
        ChunkGames {
            input,
            next: place.offset(),
            place,
            last: None,
            end,
        }
    }

    /// Reads the next game of the chunk with `visitor`, as [`Reader::read_game`] does; `None` when none is left.
    pub fn read_game<GameVisitor: Visitor<'input>>(
        &mut self,
        visitor: &mut GameVisitor,
    ) -> Option<GameVisitor::Output> {
        if self.next >= self.end {
            return None;
        }
        let before = self.place.reader.clone();
        self.read_from(before, visitor)
    }

    /// Reads the game `before` stands before.
    fn read_from<GameVisitor: Visitor<'input>>(
        &mut self,
        before: Reader<'input>,
        visitor: &mut GameVisitor,
    ) -> Option<GameVisitor::Output> {
        let output = self.place.reader.read_game(visitor);
        self.next = self.place.offset();
        // Past the last game, closed comments alone may be left: they are none.
        let output = output?;
        let movetext = self.place.base + self.place.reader.movetext_offset();
        self.last = Some(LastGame {
            before,
            movetext: self.input.get(movetext..self.next).unwrap_or_default(),
        });
        Some(output)
    }

    /// Reads the last game read once more; `None` when none was read.
    ///
    /// For a visitor that skips the moves of a game on the faith of its tags, then doubts them.
    pub fn read_game_again<GameVisitor: Visitor<'input>>(
        &mut self,
        visitor: &mut GameVisitor,
    ) -> Option<GameVisitor::Output> {
        let before = self.last.as_ref()?.before.clone();
        self.place.reader = before.clone();
        self.read_from(before, visitor)
    }

    /// The bytes of the last game read, from the end of its tags to what follows the game, even when its visitor skipped them; empty when none was read.
    #[must_use]
    pub fn movetext(&self) -> &'input [u8] {
        self.last.as_ref().map_or(&[], |game| game.movetext)
    }

    /// The offset in the whole text from which [`PgnError::offset`](edwards::PgnError::offset) counts in this chunk.
    #[must_use]
    pub const fn base(&self) -> usize {
        self.place.base
    }

    /// Reads past the games left.
    fn finish(mut self) -> Place<'input> {
        while self.read_game(&mut Passing).is_some() {}
        self.place
    }
}

/// Reads past a game.
struct Passing;

impl Visitor<'_> for Passing {
    type Output = ();

    fn begin_movetext(&mut self) -> Control {
        Control::Skip
    }

    fn end_game(&mut self) {}
}

/// Calls `on_chunk` once for each chunk of the games of `input`, from several threads, and gives what it makes of each, in the order of the text.
///
/// Together, the chunks hold the games one [`Reader`] reads from the start of `input` to its end, each once, whatever the options; what the reader takes for a game and that has neither tag nor move, such as a result written twice, is among them. A chunk is of whole games, and starts at least the bytes asked after the one before. It can start only after a line that opens a tag in its first column: a text without one, such as games without tags, is one chunk, read by one thread. The games `on_chunk` leaves unread are passed over.
///
/// `on_chunk` may be called for a chunk whose start was guessed wrong; what it makes of it is dropped, so it gives its work back instead of writing it elsewhere. The chunk is then read again on the calling thread: a text that misleads every guess, such as tags with no movetext, takes the time of two readings.
///
/// ```
/// use edwards::{GameResult, Visitor, Control};
/// use luigi::dispatcher::DispatchOptions;
/// use luigi::parallel_reader::read_chunks;
///
/// /// Counts the draws.
/// struct Draws(usize);
///
/// impl Visitor<'_> for Draws {
///     type Output = ();
///
///     fn result(&mut self, result: GameResult) -> Control {
///         self.0 += usize::from(result == GameResult::Draw);
///         Control::Continue
///     }
///
///     fn end_game(&mut self) {}
/// }
///
/// let pgn = b"[Event \"A\"]\n\n1. e4 1/2-1/2\n\n[Event \"B\"]\n\n1. d4 1-0\n\n[Event \"C\"]\n\n1. c4 1/2-1/2\n";
/// let draws = read_chunks(pgn, DispatchOptions::default(), |games| {
///     let mut draws = Draws(0);
///     while games.read_game(&mut draws).is_some() {}
///     draws.0
/// });
/// assert_eq!(draws.iter().sum::<usize>(), 2);
/// ```
///
/// # Panics
///
/// When `on_chunk` panics, with its panic, once the other chunks are done; not when it panics over a chunk guessed wrong. When the system cannot start a thread.
pub fn read_chunks<'input, Output, OnChunk>(
    input: &'input [u8],
    options: DispatchOptions,
    on_chunk: OnChunk,
) -> Vec<Output>
where
    Output: Send,
    OnChunk: Fn(&mut ChunkGames<'input>) -> Output + Sync,
{
    let starts = guess_starts(input, options.chunk_bytes().get());
    read_from(input, &starts, options.threads().get(), on_chunk).0
}

/// The start of the text, then where games are guessed to start, `chunk_bytes` apart or more.
fn guess_starts(input: &[u8], chunk_bytes: usize) -> Vec<Place<'_>> {
    let mut starts = vec![Place::new(input, 0)];
    let mut from = chunk_bytes;
    while let Some(line) = tag_line_from(input, from) {
        let mut place = Place::new(input, line);
        // The line may be in the middle of a game's tags: the next game starts the chunk.
        place.reader.read_game(&mut Passing);
        let start = place.offset();
        if start >= input.len() {
            break;
        }
        from = start.saturating_add(chunk_bytes);
        starts.push(place);
    }
    starts
}

/// The first line after `from` that opens a tag in its first column.
fn tag_line_from(input: &[u8], from: usize) -> Option<usize> {
    let mut line = from;
    loop {
        let rest = input.get(line..)?;
        line += rest.iter().position(|&byte| byte == b'\n')? + 1;
        if input.get(line..).is_some_and(opens_tag) {
            return Some(line);
        }
    }
}

/// Whether `line` starts with `[`, a tag's name and a quote: there, the reader ends a comment or a value left open.
fn opens_tag(line: &[u8]) -> bool {
    let Some([b'[', rest @ ..]) = line.get(..) else {
        return false;
    };
    let name = rest
        .iter()
        .take_while(|&&byte| byte.is_ascii_alphanumeric() || byte == b'_')
        .count();
    let value = rest.iter().skip(name).find(|&&byte| !matches!(byte, b' ' | b'\t'));
    rest.first().is_some_and(u8::is_ascii_alphabetic) && value == Some(&b'"')
}

/// What `on_chunk` makes of the chunks that start at `starts`, the first of which is right, and how many of the others were not and were read again.
fn read_from<'input, Output, OnChunk>(
    input: &'input [u8],
    starts: &[Place<'input>],
    threads: usize,
    on_chunk: OnChunk,
) -> (Vec<Output>, usize)
where
    Output: Send,
    OnChunk: Fn(&mut ChunkGames<'input>) -> Output + Sync,
{
    let end_of = |index: usize| starts.get(index + 1).map_or(input.len(), Place::offset);
    let read = |place: Place<'input>, end: usize| {
        let mut games = ChunkGames::new(input, place, end);
        let output = on_chunk(&mut games);
        (output, games.finish())
    };
    // A panic is kept with its chunk: it counts only if the chunk does.
    let chunks = on_threads(threads, starts, |index, place| {
        catch_unwind(AssertUnwindSafe(|| read(place.clone(), end_of(index))))
    });

    let mut outputs = Vec::with_capacity(chunks.len());
    let mut wrong = 0;
    // Where the reader of the chunks before stands.
    let mut reached: Option<Place<'input>> = None;
    for (index, chunk) in chunks {
        let end = end_of(index);
        match reached {
            Some(place) if Some(place.offset()) != starts.get(index).map(Place::offset) => {
                wrong += 1;
                if place.offset() < end {
                    let (output, after) = read(place, end);
                    outputs.push(output);
                    reached = Some(after);
                } else {
                    reached = Some(place);
                }
            }
            _ => {
                let (output, after) = chunk.unwrap_or_else(|panic| resume_unwind(panic));
                outputs.push(output);
                reached = Some(after);
            }
        }
    }
    (outputs, wrong)
}

/// What `on_item` makes of each of `items` and its index, called from `threads` threads that take the next one as they are free, in the order of the items.
fn on_threads<Item: Sync, Output: Send>(
    threads: usize,
    items: &[Item],
    on_item: impl Fn(usize, &Item) -> Output + Sync,
) -> Vec<(usize, Output)> {
    let next = AtomicUsize::new(0);
    let work = || {
        let mut done = Vec::new();
        loop {
            let index = next.fetch_add(1, Ordering::Relaxed);
            let Some(item) = items.get(index) else {
                return done;
            };
            done.push((index, on_item(index, item)));
        }
    };
    let mut results = Vec::with_capacity(items.len());
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads.min(items.len())).map(|_| scope.spawn(work)).collect();
        for worker in workers {
            match worker.join() {
                Ok(done) => results.extend(done),
                Err(panic) => resume_unwind(panic),
            }
        }
    });
    results.sort_unstable_by_key(|&(index, _)| index);
    results
}

#[cfg(test)]
mod tests {
    use super::{ChunkGames, Passing, Place, guess_starts, read_from};

    const GAMES: &[u8] = b"[Site \"a\"]\n[Event \"A\"]\n\n1. e4 *\n\n[Site \"b\"]\n[Event \"B\"]\n\n1. d4 *\n\n[Event \"C\"]\n\n1. c4 *\n";

    /// Where each game of the chunk starts.
    fn offsets(games: &mut ChunkGames<'_>) -> Vec<usize> {
        let mut offsets = Vec::new();
        loop {
            let offset = games.place.offset();
            if games.read_game(&mut Passing).is_none() {
                return offsets;
            }
            offsets.push(offset);
        }
    }

    fn read(starts: &[usize], threads: usize) -> (Vec<usize>, usize) {
        let starts: Vec<Place<'_>> = starts.iter().map(|&start| Place::new(GAMES, start)).collect();
        let (chunks, wrong) = read_from(GAMES, &starts, threads, offsets);
        (chunks.concat(), wrong)
    }

    #[test]
    fn a_right_guess_is_kept() {
        assert_eq!(read(&[0], 1), (vec![0, 33, 66], 0));
        assert_eq!(read(&[0, 33, 66], 2), (vec![0, 33, 66], 0));
    }

    /// A chunk started at the second tag of a game would give that game twice, the second time without its first tag.
    #[test]
    fn a_chunk_guessed_wrong_is_read_again() {
        for threads in [1, 3] {
            assert_eq!(read(&[0, 11], threads), (vec![0, 33, 66], 1));
            assert_eq!(read(&[0, 44, 66], threads), (vec![0, 33, 66], 1));
            assert_eq!(read(&[0, 11, 44], threads), (vec![0, 33, 66], 2));
        }
    }

    /// The game before goes past the whole chunk.
    #[test]
    fn a_chunk_inside_a_game_is_dropped() {
        assert_eq!(read(&[0, 11, 24, 33], 2), (vec![0, 33, 66], 2));
    }

    /// Lines that look like tags inside one long comment, or inside many: a chunk started at each would read on to the end of the text.
    #[test]
    fn the_bytes_read_stay_in_proportion_to_the_text() {
        let open = b"[x]\n1-0\n{\n".repeat(2_000);
        let closed = [&b"[Event \"A\"]\n\n1. e4 "[..], &b"{\n[x]\n1-0\n}\n".repeat(2_000)].concat();
        for input in [open, closed] {
            let starts = guess_starts(&input, 100);
            let read: usize = starts
                .iter()
                .enumerate()
                .map(|(index, start)| {
                    let end = starts.get(index + 1).map_or(input.len(), Place::offset);
                    let after = ChunkGames::new(&input, start.clone(), end).finish();
                    after.offset() - start.offset()
                })
                .sum();
            assert!(read < 4 * input.len(), "{read} bytes read of {}", input.len());
        }
    }
}
