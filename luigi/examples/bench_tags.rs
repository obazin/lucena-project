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
//! Optional second positional argument overrides `DispatchConfig::threads`.
//! Optional third overrides `chunk_bytes` (in KB; `4096` = 4 MB).
//!
//! Times two phases:
//!
//! 1. **slice** — `dispatch` with a no-op callback. The bytewise
//!    baseline; isolates the chunker + slicer.
//! 2. **tags** — `dispatch` + `extract_tags_in_games` per chunk. Adds
//!    PGN tokenisation + per-game tag copying, but **no SAN replay**
//!    and **no Zobrist/FEN compute** — that's the headline difference
//!    versus `examples/bench.rs`'s parse phase, which does both.
//!
//! Mirrors the positions bench's mmap + warm-touch pattern so the
//! timed region is just the pipeline.

#![expect(
    unsafe_code,
    clippy::cast_precision_loss,
    clippy::expect_used,
    clippy::similar_names,
    reason = "a benchmark run by hand: it maps a file, prints rates and stops on any failure"
)]

use luigi::dispatcher::{self, DispatchConfig};
use luigi::extract_tags_in_games;
use memmap2::Mmap;
use std::fs::File;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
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
    let file = File::open(&path).expect("open PGN file");
    // SAFETY: the file is only read, and nothing else writes to it during the run.
    let mmap = unsafe { Mmap::map(&file).expect("mmap PGN file") };
    let bytes: &[u8] = &mmap;
    let total_bytes = bytes.len();
    let mb = total_bytes as f64 / (1024.0 * 1024.0);
    eprintln!("size:   {mb:.2} MB ({total_bytes} bytes)");

    let threads_override: Option<usize> = std::env::args().nth(2).and_then(|s| s.parse().ok());
    let chunk_kb_override: Option<usize> = std::env::args().nth(3).and_then(|s| s.parse().ok());
    let mut cfg = DispatchConfig::default();
    if let Some(t) = threads_override {
        cfg.threads = t;
    }
    if let Some(kb) = chunk_kb_override {
        cfg.chunk_bytes = kb * 1024;
    }
    eprintln!(
        "config: chunk_bytes={} ({} KB), threads={}",
        cfg.chunk_bytes,
        cfg.chunk_bytes / 1024,
        cfg.threads,
    );
    eprintln!();

    // Touch every page once so the mmap is resident before the first
    // timed phase. Otherwise phase 1 also pays for OS page faults and
    // skews the comparison with phase 2.
    let mut touch_sum: u64 = 0;
    for &b in bytes.iter().step_by(4096) {
        touch_sum = touch_sum.wrapping_add(u64::from(b));
    }
    std::hint::black_box(touch_sum);

    // ── Phase 1: slice only ──────────────────────────────────────────
    let games = AtomicUsize::new(0);
    let t = Instant::now();
    dispatcher::dispatch(bytes, &cfg, |_| {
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
    dispatcher::dispatch(bytes, &cfg, |game_bytes| {
        for result in extract_tags_in_games(game_bytes) {
            match result {
                Ok(g) => {
                    accepted.fetch_add(1, Ordering::Relaxed);
                    tags_total.fetch_add(g.tags.len() as u64, Ordering::Relaxed);
                    let b: usize = g.tags.iter().map(|(k, v)| k.len() + v.len()).sum();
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
