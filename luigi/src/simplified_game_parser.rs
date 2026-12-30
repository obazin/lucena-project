//! High-level orchestrator yielding **one batch of [`SimplifiedGame`]
//! values per chunk** processed by the dispatcher.
//!
//! Each worker thread (driven by [`crate::dispatcher::dispatch_chunks`])
//! runs one reader over its chunk via [`crate::extract_tags_in_games`].
//! The reader gives each game's tags and where the game starts; its raw
//! movetext bytes are those after its tags, up to the start of the next
//! game that has tags.
//!
//! Every chunk produces exactly one `Vec<SimplifiedGame>`, then the
//! worker sends that vector through a bounded `mpsc::sync_channel`
//! sized at `cfg.threads`. Iteration is **pipelined**: the producer
//! thread keeps parsing while the consumer drains finished batches,
//! so total wall time is roughly `max(parse, consume)` rather than
//! `parse + consume`. `.next()` only ever blocks the consumer (when
//! no batch is ready yet); workers only ever block on `send()` (when
//! the channel is full because the consumer fell behind by more than
//! `cfg.threads` batches).
//!
//! Batch size is implicitly the chunk's game density (~4 MB by
//! default → typically a few thousand games per batch). The fixed
//! granularity matches a natural transaction unit for downstream
//! storage layers — one batch == one commit.
//!
//! Game order across chunks is not preserved; order within a batch
//! follows the source file. Tokeniser-failed games are silently
//! skipped.

use crate::dispatcher::{self, DispatchConfig};
use crate::moves_text::movetext_bytes;
use crate::{GameTags, extract_tags_in_games};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread::JoinHandle;

/// One game's parsed headers plus raw movetext bytes.
///
/// Owned (no borrows of the input buffer) so values can be moved
/// across threads.
#[derive(Debug, Clone)]
pub struct SimplifiedGame {
    /// `(name, value)` tag pairs in source order, as raw bytes. Same
    /// shape as [`crate::GameTags::tags`] — see that type for why
    /// values are not decoded.
    pub headers: Vec<(Vec<u8>, Vec<u8>)>,
    /// Bytes after the blank line separating the `[Tag ...]` block
    /// from the moves. Variations, comments, and NAGs are preserved
    /// verbatim; nothing is parsed inside this field.
    pub moves_text: Vec<u8>,
}

/// Iterator returned by [`iter_simplified_game_batches`].
///
/// Each `next()` pulls one batch of games — the full output of one
/// dispatcher chunk — off a bounded channel fed by the producer
/// thread. Dropping the iterator early closes the channel; the
/// producer's sends then fail silently and it exits once the
/// dispatcher's chunk queue is drained.
pub struct SimplifiedGameBatchIter {
    rx: Receiver<Vec<SimplifiedGame>>,
    /// Held to keep the producer thread alive for the iterator's
    /// lifetime; never joined explicitly.
    _producer: JoinHandle<()>,
}

impl Iterator for SimplifiedGameBatchIter {
    type Item = Vec<SimplifiedGame>;

    fn next(&mut self) -> Option<Vec<SimplifiedGame>> {
        self.rx.recv().ok()
    }
}

/// Process `bytes` in parallel and return an iterator over batches of
/// [`SimplifiedGame`] values — one batch per dispatcher chunk
/// (default chunk size ~4 MB, i.e. a few thousand games per batch).
///
/// Returns immediately; parsing happens on a background producer
/// thread and overlaps with the consumer's iteration. Each batch is a
/// complete chunk's worth of games and is a natural unit of work for
/// downstream consumers: a DB-backed consumer can run one transaction
/// per batch, a file writer can flush once per batch, etc. To
/// iterate game-by-game instead, call `.flatten()` on the returned
/// iterator.
///
/// Takes ownership of the input buffer via any `B` implementing
/// `AsRef<[u8]> + Send + Sync + 'static` — typical inputs are an owned
/// byte vector, a `memmap2::Mmap`, or a shared `Arc` of bytes. The
/// iterator keeps `bytes` alive until both itself and the producer
/// thread are done.
///
/// Batch order across the input is not preserved (chunks complete on
/// whichever worker drains them first); order within a batch is the
/// source order. Tokeniser-failed games are silently skipped; use
/// [`crate::extract_tags_in_games`] directly if you need error
/// visibility.
///
/// # Example
///
/// ```
/// use luigi::{iter_simplified_game_batches, dispatcher::DispatchConfig};
///
/// let pgn: Vec<u8> = b"[Event \"A\"]\n\n1. e4 e5 *\n\n[Event \"B\"]\n\n1. d4 *\n".to_vec();
/// let mut events: Vec<Vec<u8>> = iter_simplified_game_batches(pgn, DispatchConfig::default())
///     .flatten()
///     .map(|g| g.headers[0].1.clone())
///     .collect();
/// events.sort();
/// assert_eq!(events, vec![b"A".to_vec(), b"B".to_vec()]);
/// ```
pub fn iter_simplified_game_batches<B>(bytes: B, cfg: DispatchConfig) -> SimplifiedGameBatchIter
where
    B: AsRef<[u8]> + Send + Sync + 'static,
{
    // One batch = one chunk. Capacity = worker count means every
    // worker can hand off a finished batch without blocking, while
    // capping in-flight memory at `threads` batches.
    let cap = cfg.threads.max(1);
    let (tx, rx) = sync_channel::<Vec<SimplifiedGame>>(cap);
    let bytes = Arc::new(bytes);

    let producer = std::thread::spawn(move || {
        let slice: &[u8] = (*bytes).as_ref();
        run_dispatch(slice, &cfg, &tx);
    });

    SimplifiedGameBatchIter {
        rx,
        _producer: producer,
    }
}

/// Drive `dispatcher::dispatch_chunks`, building one
/// `Vec<SimplifiedGame>` per chunk and forwarding it through `tx`.
/// Send failures (consumer dropped) are ignored — the dispatch
/// continues until its chunk queue is empty.
fn run_dispatch(bytes: &[u8], cfg: &DispatchConfig, tx: &SyncSender<Vec<SimplifiedGame>>) {
    dispatcher::dispatch_chunks(bytes, cfg, |chunk| {
        let batch = process_chunk(chunk);
        if !batch.is_empty() {
            let _ = tx.send(batch);
        }
    });
}

/// Read every game in `chunk`, pairing each game's tags with its raw
/// movetext bytes, and return the whole chunk's worth as one
/// `Vec<SimplifiedGame>`.
///
/// A game runs from its first tag to the first tag of the next game, both
/// found by the reader, so a tag always goes with its own movetext: text the
/// reader takes for a game without tags (a result written twice) stays in the
/// movetext before it, and a literal `[Event ` inside a comment ends nothing.
/// A game with a comment left open is dropped.
fn process_chunk(chunk: &[u8]) -> Vec<SimplifiedGame> {
    let mut reader = extract_tags_in_games(chunk);
    let mut games = Vec::new();
    // The game whose end is not known yet: it is where the next one starts.
    let mut open: Option<(usize, GameTags)> = None;
    let mut close = |open: Option<(usize, GameTags)>, end: usize| {
        if let Some((start, tags)) = open {
            games.push(SimplifiedGame {
                headers: tags.tags,
                moves_text: movetext_bytes(&chunk[start..end]).to_vec(),
            });
        }
    };
    while let Some(game) = reader.next_located() {
        if let Some(start) = game.start {
            close(open.take(), start);
            open = game.tags.ok().map(|tags| (start, tags));
        }
    }
    close(open, chunk.len());
    games
}

#[cfg(test)]
mod tests {
    use super::*;

    fn collect_games<B>(bytes: B, cfg: DispatchConfig) -> Vec<SimplifiedGame>
    where
        B: AsRef<[u8]> + Send + Sync + 'static,
    {
        iter_simplified_game_batches(bytes, cfg).flatten().collect()
    }

    #[test]
    fn two_games_round_trip_through_iterator() {
        let pgn: Vec<u8> = b"[Event \"A\"]\n\n1. e4 e5 *\n\n[Event \"B\"]\n\n1. d4 d5 *\n".to_vec();
        let mut games = collect_games(pgn, DispatchConfig::default());
        assert_eq!(games.len(), 2);
        // Batch order across chunks is not guaranteed; sort by event
        // so assertions are deterministic.
        games.sort_by_key(|g| g.headers[0].1.clone());
        assert_eq!(games[0].headers[0], (b"Event".to_vec(), b"A".to_vec()));
        // Game A's slice includes the trailing `\n\n` separator before
        // `[Event "B"]` — that's how the slicer's per-game boundaries
        // work, so the movetext field reflects it.
        assert_eq!(games[0].moves_text, b"1. e4 e5 *\n\n");
        assert_eq!(games[1].headers[0], (b"Event".to_vec(), b"B".to_vec()));
        assert_eq!(games[1].moves_text, b"1. d4 d5 *\n");
    }

    #[test]
    fn iterator_handles_empty_buffer() {
        let batches: Vec<Vec<SimplifiedGame>> =
            iter_simplified_game_batches(Vec::<u8>::new(), DispatchConfig::default()).collect();
        assert!(batches.is_empty());
    }

    #[test]
    fn malformed_game_is_skipped_not_panicked() {
        // Unterminated `{ comment` — the tokeniser fails. The iterator
        // must skip the game, not panic.
        let pgn: Vec<u8> = b"[Event \"A\"]\n\n1. e4 { never closed *\n".to_vec();
        let games = collect_games(pgn, DispatchConfig::default());
        assert!(games.len() <= 1);
    }

    #[test]
    fn a_comment_left_open_drops_its_game_alone() {
        let pgn = b"[Event \"A\"]\n\n1. e4 { open\n\n[Event \"B\"]\n\n1. d4 *\n".to_vec();
        let games = collect_games(pgn, DispatchConfig::default());
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].headers, vec![(b"Event".to_vec(), b"B".to_vec())]);
        assert_eq!(games[0].moves_text, b"1. d4 *\n");
    }

    #[test]
    fn a_result_after_a_blank_line_leaves_the_next_games_their_own_moves() {
        // A forfeited game as TWIC writes it: a comment, a blank line, the
        // result.
        let pgn = b"[Event \"A\"]\n\n{ defaulted }\n\n0-1\n\n[Event \"B\"]\n\n1. d4 *\n";
        let games = process_chunk(pgn);
        assert_eq!(games.len(), 2);
        assert_eq!(games[0].moves_text, b"{ defaulted }\n\n0-1\n\n");
        assert_eq!(games[1].headers, vec![(b"Event".to_vec(), b"B".to_vec())]);
        assert_eq!(games[1].moves_text, b"1. d4 *\n");
    }

    #[test]
    fn a_tag_quoted_in_a_comment_starts_no_game() {
        let pgn = b"[Event \"A\"]\n\n1. e4 {see [Event \"X\"]} e5 *\n\n[Event \"B\"]\n\n1. d4 *\n";
        let games = process_chunk(pgn);
        let movetexts: Vec<&[u8]> = games.iter().map(|game| game.moves_text.as_slice()).collect();
        assert_eq!(
            movetexts,
            [
                b"1. e4 {see [Event \"X\"]} e5 *\n\n".as_slice(),
                b"1. d4 *\n".as_slice()
            ]
        );
    }

    #[test]
    fn moves_text_preserves_comments_and_variations() {
        let pgn: Vec<u8> = b"[Event \"A\"]\n\n1. e4 {best by test} e5 (1... c5) 2. Nf3 *\n".to_vec();
        let games = collect_games(pgn, DispatchConfig::default());
        assert_eq!(games.len(), 1);
        assert!(
            games[0]
                .moves_text
                .windows(b"{best by test}".len())
                .any(|w| w == b"{best by test}")
        );
        assert!(
            games[0]
                .moves_text
                .windows(b"(1... c5)".len())
                .any(|w| w == b"(1... c5)")
        );
    }

    #[test]
    fn one_batch_per_chunk() {
        // Two tiny games + tiny chunk cap == two chunks == two batches.
        let pgn: Vec<u8> = b"[Event \"A\"]\n\n1. e4 *\n\n[Event \"B\"]\n\n1. d4 *\n".to_vec();
        let cfg = DispatchConfig {
            chunk_bytes: 1,
            threads: 2,
        };
        let batches: Vec<Vec<SimplifiedGame>> = iter_simplified_game_batches(pgn, cfg).collect();
        assert_eq!(batches.len(), 2);
        for b in &batches {
            assert_eq!(b.len(), 1, "tiny-chunk config yields one game per batch");
        }
    }
}
