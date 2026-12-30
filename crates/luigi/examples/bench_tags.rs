//! End-to-end throughput benchmark for the **tags** extractor.
//!
//! Usage:
//!
//! ```text
//! cargo run --release --example bench_tags -- ~/Documents/BigDB.pgn
//! cargo run --release --example bench_tags -- ~/Documents/BigDB.pgn 10
//! cargo run --release --example bench_tags -- ~/Documents/BigDB.pgn 10 4096
//! ```
//!
//! Optional second positional argument: the number of threads.
//! Optional third: the size of a chunk (in KB; `4096` = 4 MB).
//!
//! Times two phases:
//!
//! 1. **slice**: `dispatch` with a callback that does nothing, the cost of finding the games.
//! 2. **tags**: `dispatch` with `extract_tags_in_game` on each game, which reads it whole and copies its tags, its moves neither converted nor played.
//!
//! The file is read into memory before the first phase, so the timed region is the pipeline alone.

#![expect(
    clippy::cast_precision_loss,
    clippy::expect_used,
    reason = "a benchmark run by hand: it prints rates and stops on any failure"
)]

use luigi::dispatcher::{self, DispatchOptions};
use luigi::{PgnFile, extract_tags_in_games};
use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Instant;

/// The bytes of a kilobyte.
const KILOBYTE: NonZeroUsize = NonZeroUsize::MIN.saturating_add(1023);

fn main() {
    let path: PathBuf = std::env::args().nth(1).map_or_else(
        || {
            let home = std::env::var("HOME").expect("HOME not set");
            PathBuf::from(home).join("Documents/BigDB.pgn")
        },
        PathBuf::from,
    );

    eprintln!("file:   {}", path.display());
    let file = PgnFile::open(&path).expect("open the PGN file");
    let bytes = file.as_bytes();
    let total_bytes = bytes.len();
    eprintln!("size:   {:.2} MB ({total_bytes} bytes)", megabytes(total_bytes as f64));

    let number = |index: usize| {
        std::env::args()
            .nth(index)
            .and_then(|text| text.parse::<NonZeroUsize>().ok())
    };
    let mut options = DispatchOptions::default();
    if let Some(threads) = number(2) {
        options = options.with_threads(threads);
    }
    if let Some(kilobytes) = number(3) {
        options = options.with_chunk_bytes(kilobytes.saturating_mul(KILOBYTE));
    }
    eprintln!(
        "config: chunk_bytes={}, threads={}",
        options.chunk_bytes(),
        options.threads()
    );
    eprintln!();

    // ── Phase 1: slice only ──────────────────────────────────────────
    let games = AtomicUsize::new(0);
    let start = Instant::now();
    dispatcher::dispatch(bytes, options, |_| {
        games.fetch_add(1, Ordering::Relaxed);
    });
    let seconds = start.elapsed().as_secs_f64();
    report("slice", seconds, total_bytes, games.into_inner());

    // ── Phase 2: slice + extract_tags_in_games per game ─────────────
    let read = AtomicUsize::new(0);
    let refused = AtomicUsize::new(0);
    let tags = AtomicU64::new(0);
    let tag_bytes = AtomicU64::new(0);
    let start = Instant::now();
    dispatcher::dispatch(bytes, options, |game| {
        for result in extract_tags_in_games(game) {
            if let Ok(game_tags) = result {
                let pairs = game_tags.pairs();
                let length: usize = pairs.iter().map(|(name, value)| name.len() + value.len()).sum();
                read.fetch_add(1, Ordering::Relaxed);
                tags.fetch_add(pairs.len() as u64, Ordering::Relaxed);
                tag_bytes.fetch_add(length as u64, Ordering::Relaxed);
            } else {
                // A comment left open: the game is counted and passed over.
                refused.fetch_add(1, Ordering::Relaxed);
            }
        }
    });
    let seconds = start.elapsed().as_secs_f64();
    let (read, refused) = (read.into_inner(), refused.into_inner());
    let tags = tags.into_inner() as f64;
    report("tags", seconds, total_bytes, read + refused);
    eprintln!(
        "        refused={refused}, tags={tags} ({:.2} M tags/s, avg {:.1} tags/game), tag_bytes={:.2} MB",
        tags / seconds / 1.0e6,
        tags / read.max(1) as f64,
        megabytes(tag_bytes.into_inner() as f64),
    );
}

/// Prints what one phase did, and at what rate.
fn report(label: &str, seconds: f64, bytes: usize, games: usize) {
    eprintln!(
        "{label:<6}  {seconds:>7.3}s   {:>7.1} MB/s   {:>9.0} games/s   games={games}",
        megabytes(bytes as f64) / seconds,
        games as f64 / seconds,
    );
}

fn megabytes(bytes: f64) -> f64 {
    bytes / (1024.0 * 1024.0)
}
