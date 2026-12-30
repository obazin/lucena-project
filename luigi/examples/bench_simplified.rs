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
//! Optional second positional argument overrides `DispatchConfig::threads`.
//! Optional third overrides `chunk_bytes` (in KB; `4096` = 4 MB).
//!
//! Measures one phase: drain the iterator returned by
//! `import_simplified_games_from_pgn` to completion. The convenience
//! call mmaps the file and hands the bytes to
//! `iter_simplified_game_batches`, which combines slice + dispatch +
//! per-chunk tag-extraction + movetext-bytes split, then funnels one
//! batch (≈ one chunk's worth of games) per send through a bounded
//! mpsc channel.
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

use luigi::import_simplified_games_from_pgn;
use std::path::PathBuf;
use std::time::Instant;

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
    let mb = total_bytes as f64 / (1024.0 * 1024.0);
    eprintln!("size:   {mb:.2} MB ({total_bytes} bytes)");

    let threads_override: Option<usize> = std::env::args().nth(2).and_then(|s| s.parse().ok()).or(Some(8));
    let chunk_kb_override: Option<usize> = std::env::args().nth(3).and_then(|s| s.parse().ok());
    let chunk_bytes_override = chunk_kb_override.map(|kb| kb * 1024);
    eprintln!(
        "config: chunk_bytes={}, threads={}",
        chunk_bytes_override.map_or_else(|| "default".into(), |n| format!("{} ({} KB)", n, n / 1024)),
        threads_override.map_or_else(|| "default".into(), |n| n.to_string()),
    );
    eprintln!();

    let mut games: u64 = 0;
    let mut tags: u64 = 0;
    let mut moves_bytes: u64 = 0;
    let mut batches: u64 = 0;
    let t = Instant::now();
    let iter =
        import_simplified_games_from_pgn(&path, chunk_bytes_override, threads_override).expect("open + mmap PGN file");
    for batch in iter {
        batches += 1;
        for game in &batch {
            games += 1;
            tags += game.headers.len() as u64;
            moves_bytes += game.moves_text.len() as u64;
        }
        std::hint::black_box(&batch);
    }
    let secs = t.elapsed().as_secs_f64();

    eprintln!(
        "simplified  {:>7.3}s   {:>7.1} MB/s   {:>9.0} games/s",
        secs,
        mb / secs,
        games as f64 / secs,
    );
    eprintln!(
        "                games={}, tags={} ({:.2} M tags/s, avg {:.1} tags/game)",
        games,
        tags,
        tags as f64 / secs / 1.0e6,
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
