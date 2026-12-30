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
    clippy::similar_names,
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
    let mb = total_bytes as f64 / (1024.0 * 1024.0);
    eprintln!("size:   {mb:.2} MB ({total_bytes} bytes)");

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
    let t = Instant::now();
    dispatcher::dispatch(bytes, options, |_| {
        games.fetch_add(1, Ordering::Relaxed);
    });
    let slice_secs = t.elapsed().as_secs_f64();
    let n_games = games.load(Ordering::Relaxed);
    report("slice ", slice_secs, total_bytes, n_games, n_games, 0);

    // ── Phase 2: slice + extract_tags_in_games per chunk ────────────
    let accepted = AtomicUsize::new(0);
    let io_err = AtomicUsize::new(0);
    let tags_total = AtomicU64::new(0);
    let tag_bytes_total = AtomicU64::new(0);
    let t = Instant::now();
    dispatcher::dispatch(bytes, options, |game_bytes| {
        for result in extract_tags_in_games(game_bytes) {
            match result {
                Ok(g) => {
                    accepted.fetch_add(1, Ordering::Relaxed);
                    tags_total.fetch_add(g.pairs().len() as u64, Ordering::Relaxed);
                    let b: usize = g.pairs().iter().map(|(k, v)| k.len() + v.len()).sum();
                    tag_bytes_total.fetch_add(b as u64, Ordering::Relaxed);
                }
                Err(_) => {
                    // Tokeniser-level malformation (unterminated comment,
                    // EOF mid-tag). Count and move on.
                    io_err.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
    });
    let tags_secs = t.elapsed().as_secs_f64();
    let a = accepted.load(Ordering::Relaxed);
    let e = io_err.load(Ordering::Relaxed);
    let t_total = tags_total.load(Ordering::Relaxed);
    let tb_total = tag_bytes_total.load(Ordering::Relaxed);
    report("tags  ", tags_secs, total_bytes, a + e, a, 0);
    eprintln!(
        "                tags={} ({:.2} M tags/s, avg {:.1} tags/game), \
         tag_bytes={:.2} MB, io_err_games={}",
        t_total,
        t_total as f64 / tags_secs / 1.0e6,
        t_total as f64 / a.max(1) as f64,
        tb_total as f64 / (1024.0 * 1024.0),
        e,
    );
}

fn report(label: &str, secs: f64, bytes: usize, games: usize, accepted: usize, rejected: usize) {
    let mb = bytes as f64 / (1024.0 * 1024.0);
    eprintln!(
        "{label}  {:>7.3}s   {:>7.1} MB/s   {:>9.0} games/s   total={} accepted={} rejected={}",
        secs,
        mb / secs,
        games as f64 / secs,
        games,
        accepted,
        rejected,
    );
}
