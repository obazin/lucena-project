//! End-to-end throughput benchmark for the **simplified-game**
//! path-based entry point [`import_simplified_games_from_pgn`].
//!
//! Usage:
//!
//! ```text
//! cargo run --release --example bench_simplified -- ~/Documents/BigDB.pgn
//! cargo run --release --example bench_simplified -- ~/Documents/BigDB.pgn 10
//! cargo run --release --example bench_simplified -- ~/Documents/BigDB.pgn 10 4096
//! ```
//!
//! Optional second positional argument: the number of threads, 8 by default.
//! Optional third: the size of a chunk (in KB; `4096` = 4 MB).
//!
//! Measures one phase: the file opened, its encoding found, and every batch of the import taken.
//!
//! Reports throughput in three units: bytes/s (raw PGN throughput),
//! games/s, and tags/s (the per-game allocator load). The first run
//! against a given file pays cold-cache costs; rerun for warm numbers.

#![expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::expect_used,
    reason = "a benchmark run by hand: it prints rates and stops on any failure"
)]

use luigi::dispatcher::DispatchOptions;
use luigi::import_simplified_games_from_pgn;
use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::time::Instant;

/// The bytes of a kilobyte.
const KILOBYTE: NonZeroUsize = NonZeroUsize::MIN.saturating_add(1023);
/// The number of threads when none is given.
const THREADS: NonZeroUsize = NonZeroUsize::MIN.saturating_add(7);

fn main() {
    let path: PathBuf = std::env::args().nth(1).map_or_else(
        || {
            let home = std::env::var("HOME").expect("HOME not set");
            PathBuf::from(home).join("Documents/BigDB.pgn")
        },
        PathBuf::from,
    );

    eprintln!("file:   {}", path.display());
    let total_bytes = std::fs::metadata(&path).expect("stat PGN file").len() as usize;
    let megabytes = total_bytes as f64 / (1024.0 * 1024.0);
    eprintln!("size:   {megabytes:.2} MB ({total_bytes} bytes)");

    let number = |index: usize| {
        std::env::args()
            .nth(index)
            .and_then(|text| text.parse::<NonZeroUsize>().ok())
    };
    let mut options = DispatchOptions::default().with_threads(number(2).unwrap_or(THREADS));
    if let Some(kilobytes) = number(3) {
        options = options.with_chunk_bytes(kilobytes.saturating_mul(KILOBYTE));
    }
    eprintln!(
        "config: chunk_bytes={}, threads={}",
        options.chunk_bytes(),
        options.threads()
    );
    eprintln!();

    let mut games: u64 = 0;
    let mut tags: u64 = 0;
    let mut moves_bytes: u64 = 0;
    let mut batches: u64 = 0;
    let start = Instant::now();
    let mut skipped = 0;
    for batch in import_simplified_games_from_pgn(&path, options).expect("open the PGN file") {
        batches += 1;
        skipped += batch.skipped();
        for game in batch.games() {
            games += 1;
            tags += game.tags().pairs().len() as u64;
            moves_bytes += game.movetext().len() as u64;
        }
        std::hint::black_box(&batch);
    }
    let seconds = start.elapsed().as_secs_f64();

    eprintln!(
        "simplified  {:>7.3}s   {:>7.1} MB/s   {:>9.0} games/s",
        seconds,
        megabytes / seconds,
        games as f64 / seconds,
    );
    eprintln!(
        "                games={}, skipped={skipped}, tags={} ({:.2} M tags/s, avg {:.1} tags/game)",
        games,
        tags,
        tags as f64 / seconds / 1.0e6,
        tags as f64 / games.max(1) as f64,
    );
    eprintln!(
        "                moves_text={:.2} MB total ({:.0} avg bytes/game)",
        moves_bytes as f64 / (1024.0 * 1024.0),
        moves_bytes as f64 / games.max(1) as f64,
    );
    eprintln!(
        "                batches={} ({:.0} games/batch)",
        batches,
        games as f64 / batches.max(1) as f64,
    );
}
