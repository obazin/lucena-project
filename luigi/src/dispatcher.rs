//! Multi-threaded chunked dispatch over an in-memory PGN buffer.
//!
//! Splits a `&[u8]` into chunks aligned at `[Event ` boundaries (never
//! splitting a game), then runs a bounded worker pool that consumes
//! chunks from a shared atomic counter and invokes a user callback
//! per game.
//!
//! Input is `&[u8]`, not a file path — I/O is the consumer's choice
//! (mmap, owned `Vec<u8>`, network buffer, etc.). Output is by
//! callback; ordering is not preserved across chunks.

use crate::slicer::{EVENT_MARKER, PerGameSlices};
use bstr::ByteSlice;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Tunables for [`dispatch`]. Defaults target tournament-sized PGN
/// games (~700 B/game) on 4–8 core hardware.
#[derive(Debug, Clone)]
pub struct DispatchConfig {
    /// Soft upper bound on chunk size in bytes. The chunk ends at the
    /// last `[Event ` marker before this cap, or extends past the cap
    /// if no marker is found before EOF (a single game is never
    /// split). Default: 4 MB.
    pub chunk_bytes: usize,
    /// Number of worker threads. Default:
    /// `min(available_parallelism, 8)` — capped to avoid context-switch
    /// thrash on many-core machines.
    pub threads: usize,
}

impl Default for DispatchConfig {
    fn default() -> Self {
        Self {
            chunk_bytes: 4 * 1024 * 1024,
            threads: std::thread::available_parallelism()
                .map_or(4, std::num::NonZero::get)
                .min(8),
        }
    }
}

/// Split `input` into chunks, each starting at an `[Event ` marker.
///
/// Bytes before the first marker are dropped. A single game is never
/// split across chunks: if no marker is found before `chunk_bytes`,
/// the chunk extends forward to the next marker or EOF. Returns an
/// empty vec if `input` has no `[Event ` marker.
///
/// Concatenating the returned chunks reproduces `input` from the first
/// marker onwards, byte-for-byte. Exposed publicly so consumers can
/// drive their own parallelism shape without re-implementing the
/// alignment.
///
/// # Panics
///
/// Panics if `chunk_bytes == 0`.
#[must_use]
pub fn chunk_at_event_boundaries(input: &[u8], chunk_bytes: usize) -> Vec<&[u8]> {
    assert!(chunk_bytes > 0, "chunk_bytes must be positive");

    let mut chunks = Vec::new();
    if input.is_empty() {
        return chunks;
    }

    let Some(mut cursor) = input.find(EVENT_MARKER) else {
        return chunks;
    };

    while cursor < input.len() {
        let soft_end = (cursor + chunk_bytes).min(input.len());

        // Find the last `[Event ` strictly after `cursor` and before
        // `soft_end`. If found, split there; otherwise extend the
        // chunk forward to the next marker (or EOF) — never split a
        // game.
        //
        // `.min(soft_end)` guards a tiny-cap edge case: when
        // `chunk_bytes < EVENT_MARKER.len()`, `search_start` would
        // otherwise exceed `soft_end` and the slice index would
        // panic. Clamping keeps the rfind window empty, so we fall
        // through to extending the chunk to the next marker.
        let search_start = (cursor + EVENT_MARKER.len()).min(soft_end);
        let chunk_end = if soft_end >= input.len() {
            input.len()
        } else if let Some(rel_pos) = input[search_start..soft_end].rfind(EVENT_MARKER) {
            search_start + rel_pos
        } else {
            match input[soft_end..].find(EVENT_MARKER) {
                Some(rel_pos) => soft_end + rel_pos,
                None => input.len(),
            }
        };

        chunks.push(&input[cursor..chunk_end]);
        cursor = chunk_end;
    }

    chunks
}

/// Process `input` in parallel, invoking `on_chunk(chunk_bytes)` once
/// per chunk.
///
/// Runs `config.threads` workers (capped at the number of chunks);
/// each pulls chunks from a shared atomic counter and hands the whole
/// chunk to `on_chunk`. Each chunk is aligned at `[Event ` boundaries
/// (see [`chunk_at_event_boundaries`]) and may contain many games —
/// it's the callback's job to iterate them, typically by driving a
/// single `edwards::Reader` over the chunk to amortise reader
/// construction across every game in it.
///
/// The callback runs on worker threads — `on_chunk` must be
/// `Send + Sync`. Panics in the callback propagate out as a runtime
/// panic from this call.
pub fn dispatch_chunks<F>(input: &[u8], config: &DispatchConfig, on_chunk: F)
where
    F: Fn(&[u8]) + Send + Sync,
{
    let chunks = chunk_at_event_boundaries(input, config.chunk_bytes);
    if chunks.is_empty() {
        return;
    }

    let next = AtomicUsize::new(0);
    let on_chunk = &on_chunk;
    let chunks = &chunks;
    let next = &next;

    std::thread::scope(|s| {
        let workers = config.threads.min(chunks.len()).max(1);
        for _ in 0..workers {
            s.spawn(move || {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= chunks.len() {
                        return;
                    }
                    on_chunk(chunks[i]);
                }
            });
        }
    });
}

/// Process `input` in parallel, invoking `on_game(game_bytes)` once
/// per game.
///
/// Convenience wrapper over [`dispatch_chunks`] that fans each chunk
/// out into per-game slices via [`PerGameSlices`]. Use this when the
/// consumer wants game-level granularity and has no need to share
/// state across games in a chunk; prefer [`dispatch_chunks`] when
/// you'd otherwise pay a fresh per-game allocation (e.g. constructing
/// a `edwards::Reader`) that could be amortised across the chunk.
///
/// The callback runs on worker threads — `on_game` must be
/// `Send + Sync`. Panics in the callback propagate out as a runtime
/// panic from this call.
pub fn dispatch<F>(input: &[u8], config: &DispatchConfig, on_game: F)
where
    F: Fn(&[u8]) + Send + Sync,
{
    dispatch_chunks(input, config, |chunk| {
        for game in PerGameSlices::new(chunk) {
            on_game(game);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::sync::{Condvar, Mutex};
    use std::time::Duration;

    fn make_games_pgn(n: usize) -> Vec<u8> {
        let mut out = Vec::new();
        for i in 0..n {
            out.extend_from_slice(
                format!("[Event \"G{i}\"]\n[White \"W{i}\"]\n[Black \"B{i}\"]\n\n1. e4 e5 *\n\n").as_bytes(),
            );
        }
        out
    }

    // ─── chunk_at_event_boundaries ──────────────────────────────────

    #[test]
    fn chunker_empty_input_returns_no_chunks() {
        assert_eq!(chunk_at_event_boundaries(b"", 1024).len(), 0);
    }

    #[test]
    fn chunker_input_without_event_marker_returns_no_chunks() {
        assert_eq!(chunk_at_event_boundaries(b"no markers here at all", 1024).len(), 0);
    }

    #[test]
    fn chunker_drops_leading_garbage_before_first_event() {
        let pgn = make_games_pgn(3);
        let mut input = b"GARBAGE\n".to_vec();
        input.extend_from_slice(&pgn);
        let chunks = chunk_at_event_boundaries(&input, 1024);
        let rebuilt: Vec<u8> = chunks.iter().flat_map(|c| c.iter().copied()).collect();
        assert_eq!(rebuilt, pgn);
    }

    #[test]
    fn chunker_small_cap_splits_at_event_boundaries() {
        let pgn = make_games_pgn(10);
        let chunks = chunk_at_event_boundaries(&pgn, 100);
        assert!(chunks.len() > 1, "small cap must produce multiple chunks");
        for c in &chunks {
            assert!(
                c.starts_with(EVENT_MARKER),
                "every chunk must start at [Event, got: {:?}",
                std::str::from_utf8(&c[..c.len().min(20)]).unwrap_or("<non-utf8>")
            );
        }
        let rebuilt: Vec<u8> = chunks.iter().flat_map(|c| c.iter().copied()).collect();
        assert_eq!(rebuilt, pgn);
    }

    #[test]
    fn chunker_huge_cap_returns_single_chunk() {
        let pgn = make_games_pgn(5);
        let chunks = chunk_at_event_boundaries(&pgn, 1 << 20);
        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0], pgn.as_slice());
    }

    #[test]
    fn chunker_tiny_cap_below_event_marker_length_does_not_panic() {
        // chunk_bytes < EVENT_MARKER.len() (7) used to panic because
        // `search_start = cursor + 7` exceeded `soft_end = cursor + 1`
        // and the `input[search_start..soft_end]` slice index aborted.
        // The chunker must extend forward to the next marker instead.
        let pgn = make_games_pgn(3);
        let chunks = chunk_at_event_boundaries(&pgn, 1);
        assert_eq!(chunks.len(), 3);
        for c in &chunks {
            assert!(c.starts_with(EVENT_MARKER));
        }
        let rebuilt: Vec<u8> = chunks.iter().flat_map(|c| c.iter().copied()).collect();
        assert_eq!(rebuilt, pgn);
    }

    #[test]
    fn chunker_extends_chunk_past_cap_to_avoid_splitting_a_game() {
        // One enormous game, cap << game size. The chunker must
        // extend rather than split.
        let mut pgn = b"[Event \"Big\"]\n\n".to_vec();
        for i in 0..1000 {
            pgn.extend_from_slice(format!("{}. e4 ", i + 1).as_bytes());
        }
        pgn.extend_from_slice(b" *\n");

        let chunks = chunk_at_event_boundaries(&pgn, 100);
        assert_eq!(chunks.len(), 1, "must not split a single game");
        assert_eq!(chunks[0].len(), pgn.len());
    }

    // ─── dispatch ────────────────────────────────────────────────────

    #[test]
    fn dispatch_visits_every_game_exactly_once() {
        let pgn = make_games_pgn(50);
        let collected = Mutex::new(Vec::<Vec<u8>>::new());
        dispatch(
            &pgn,
            &DispatchConfig {
                chunk_bytes: 64,
                threads: 4,
            },
            |game| collected.lock().unwrap().push(game.to_vec()),
        );
        let collected = collected.into_inner().unwrap();
        assert_eq!(collected.len(), 50);

        // Set-equality check: every source game appears exactly once.
        let mut sorted = collected.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), 50, "no duplicates, no missing games");
    }

    /// Shared state for the rendezvous in
    /// `dispatch_callback_runs_on_worker_threads`.
    struct Rendezvous {
        ids: HashSet<std::thread::ThreadId>,
        /// Set once the grace period expires, so the invocations that
        /// follow return immediately instead of each paying it again.
        gave_up: bool,
    }

    #[test]
    fn dispatch_callback_runs_on_worker_threads() {
        // Distinct thread ids invoking the callback; >=2 is the lower
        // bound that proves the dispatch is multithreaded.
        //
        // Merely counting them afterwards does not prove it: workers
        // pull from a shared atomic counter, so under load the first
        // one can drain every chunk before its siblings reach the loop
        // and a perfectly multithreaded dispatch still yields one id.
        //
        // So force the overlap instead of hoping for it. Each
        // invocation parks until a second thread has arrived, which
        // leaves the remaining chunks to the siblings `thread::scope`
        // has already spawned — they pick one up, arrive, and release
        // everyone. The grace period is a deadlock guard, not a
        // synchronisation device: a genuinely single-threaded dispatch
        // trips it and fails the assertion below rather than hanging.
        const WANTED: usize = 2;
        const GRACE: Duration = Duration::from_secs(30);

        let pgn = make_games_pgn(50);
        let rendezvous = Mutex::new(Rendezvous {
            ids: HashSet::new(),
            gave_up: false,
        });
        let arrived = Condvar::new();

        dispatch(
            &pgn,
            &DispatchConfig {
                chunk_bytes: 32,
                threads: 4,
            },
            |_| {
                let mut state = rendezvous.lock().unwrap();
                state.ids.insert(std::thread::current().id());

                if state.ids.len() < WANTED && !state.gave_up {
                    let (mut state, timeout) = arrived
                        .wait_timeout_while(state, GRACE, |s| s.ids.len() < WANTED && !s.gave_up)
                        .unwrap();
                    if timeout.timed_out() {
                        state.gave_up = true;
                    }
                } else {
                    drop(state);
                }
                arrived.notify_all();
            },
        );

        let distinct = rendezvous.into_inner().unwrap().ids.len();
        assert!(
            distinct >= WANTED,
            "dispatch must invoke callback on >={WANTED} threads (got {distinct})"
        );
    }

    #[test]
    fn dispatch_single_thread_config_still_works() {
        let pgn = make_games_pgn(10);
        let count = Mutex::new(0usize);
        dispatch(
            &pgn,
            &DispatchConfig {
                chunk_bytes: 1024,
                threads: 1,
            },
            |_| *count.lock().unwrap() += 1,
        );
        assert_eq!(*count.lock().unwrap(), 10);
    }

    #[test]
    fn dispatch_empty_input_invokes_callback_zero_times() {
        let count = Mutex::new(0usize);
        dispatch(b"", &DispatchConfig::default(), |_| {
            *count.lock().unwrap() += 1;
        });
        assert_eq!(*count.lock().unwrap(), 0);
    }

    #[test]
    fn dispatch_preserves_game_byte_content_exactly() {
        let pgn = make_games_pgn(20);
        let collected = Mutex::new(Vec::<Vec<u8>>::new());
        dispatch(
            &pgn,
            &DispatchConfig {
                chunk_bytes: 128,
                threads: 2,
            },
            |game| collected.lock().unwrap().push(game.to_vec()),
        );
        let mut collected = collected.into_inner().unwrap();
        collected.sort();

        let mut expected: Vec<Vec<u8>> = (0..20)
            .map(|i| format!("[Event \"G{i}\"]\n[White \"W{i}\"]\n[Black \"B{i}\"]\n\n1. e4 e5 *\n\n").into_bytes())
            .collect();
        expected.sort();
        assert_eq!(collected, expected);
    }
}
