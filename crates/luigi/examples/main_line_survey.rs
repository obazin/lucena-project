//! Survey of the main lines of a directory of PGN files: how many games have
//! one, why the others do not, and how their hashes are shared. A hash stands
//! here for a key a program would store.
//!
//! ```sh
//! cargo run --release --example main_line_survey -- <directory>
//! ```
//!
//! Keys shared by several games are split by length and by players: the same
//! two players (probable copies of one game) or different players (a line
//! shared by different games). Copies with the same `GameURL` in several
//! files are counted apart, as the same source game stored twice.

#![expect(
    clippy::cast_precision_loss,
    clippy::expect_used,
    clippy::too_many_lines,
    reason = "a survey run by hand: it prints rates and stops on any failure"
)]

use edwards::{GameStart, GameStartError, MainLineError, main_line, main_line_hash};
use luigi::slicer::PerGameSlices;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// What the survey keeps of one game.
struct Surveyed {
    outcome: Result<([u8; 32], usize), (&'static str, String)>,
    white: String,
    black: String,
    url: String,
    file: usize,
}

fn pgn_files(directory: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            pgn_files(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "pgn") {
            files.push(path);
        }
    }
}

/// Value of a tag in the tag section of one game, without unescaping.
fn tag(game: &[u8], name: &str) -> String {
    let needle = format!("[{name} \"");
    let text = String::from_utf8_lossy(game);
    text.lines()
        .take_while(|line| line.starts_with('[') || line.trim().is_empty())
        .find_map(|line| line.strip_prefix(needle.as_str()))
        .and_then(|rest| rest.rsplit_once("\"]"))
        .map_or_default(|(value, _)| value.trim().to_lowercase())
}

/// The hash of a game's main line and its number of plies, or the name of the
/// reason it has none and its message.
fn survey_game(game: &[u8]) -> Result<([u8; 32], usize), (&'static str, String)> {
    let start = GameStart::of_game(game).map_err(|error| {
        let name = match error {
            GameStartError::Variant { .. } => "variant",
            GameStartError::Fen { .. } => "start position",
            GameStartError::Tag { .. } => "broken tag",
            _ => "start",
        };
        (name, error.to_string())
    })?;
    let unreadable = |error: MainLineError| {
        let name = match error {
            MainLineError::NoMoves => "no moves",
            MainLineError::Unreadable { .. } => "unreadable",
            MainLineError::Illegal { .. } => "illegal",
            MainLineError::Ambiguous { .. } => "ambiguous",
            MainLineError::NullMove { .. } => "null move",
            _ => "other",
        };
        (name, error.to_string())
    };
    let plies = main_line(start, game).map_err(unreadable)?.split(' ').count();
    let plies = if start.is_standard() { plies } else { plies - 4 };
    let hash = main_line_hash(b"", start, game).map_err(unreadable)?;
    Ok((hash, plies))
}

fn survey_file(bytes: &[u8], file: usize, results: &mut Vec<Surveyed>) {
    for game in PerGameSlices::new(bytes) {
        results.push(Surveyed {
            outcome: survey_game(game),
            white: tag(game, "White"),
            black: tag(game, "Black"),
            url: tag(game, "GameURL"),
            file,
        });
    }
}

fn length_bucket(plies: usize) -> &'static str {
    match plies {
        0..20 => "under 20 plies",
        20..40 => "20 to 39 plies",
        _ => "40 plies or more",
    }
}

fn main() {
    let directory = std::env::args().nth(1).expect("usage: main_line_survey <directory>");
    let started = Instant::now();
    let mut files = Vec::new();
    pgn_files(Path::new(&directory), &mut files);
    files.sort();

    let threads = std::thread::available_parallelism().map_or(4, std::num::NonZero::get);
    let chunk = files.len().div_ceil(threads).max(1);
    let mut bytes_read = 0u64;
    let mut games: Vec<Surveyed> = Vec::new();
    std::thread::scope(|scope| {
        let workers: Vec<_> = files
            .chunks(chunk)
            .enumerate()
            .map(|(chunk_index, paths)| {
                scope.spawn(move || {
                    let mut results = Vec::new();
                    let mut read = 0u64;
                    for (offset, path) in paths.iter().enumerate() {
                        let Ok(bytes) = std::fs::read(path) else {
                            continue;
                        };
                        read += bytes.len() as u64;
                        survey_file(&bytes, chunk_index * chunk + offset, &mut results);
                    }
                    (results, read)
                })
            })
            .collect();
        for worker in workers {
            let (results, read) = worker.join().expect("a survey thread panicked");
            games.extend(results);
            bytes_read += read;
        }
    });
    let elapsed = started.elapsed();

    let total = games.len();
    let mut reasons: BTreeMap<&str, (usize, Vec<String>)> = BTreeMap::new();
    let mut by_key: HashMap<[u8; 32], Vec<usize>> = HashMap::new();
    for (index, game) in games.iter().enumerate() {
        match &game.outcome {
            Ok((key, _)) => by_key.entry(*key).or_default().push(index),
            Err((kind, message)) => {
                let entry = reasons.entry(kind).or_default();
                entry.0 += 1;
                if entry.1.len() < 5 {
                    entry.1.push(format!("{} ({})", message, files[game.file].display()));
                }
            }
        }
    }
    let keyed: usize = by_key.values().map(Vec::len).sum();

    println!(
        "files: {}, {:.1} GB, {:.1} s, {:.0} games/s",
        files.len(),
        bytes_read as f64 / 1e9,
        elapsed.as_secs_f64(),
        total as f64 / elapsed.as_secs_f64()
    );
    println!("games: {total}");
    println!(
        "with a key: {keyed} ({:.2} %)",
        100.0 * keyed as f64 / total.max(1) as f64
    );
    println!("without a key: {}", total - keyed);
    for (kind, (count, examples)) in &reasons {
        println!("  {kind}: {count}");
        for example in examples {
            println!("      {example}");
        }
    }

    // Keys shared by several games, after merging copies of one GameURL.
    let mut same_url_copies = 0usize;
    let mut shared: BTreeMap<(&str, &str), (usize, usize)> = BTreeMap::new();
    let mut examples: BTreeMap<(&str, &str), Vec<String>> = BTreeMap::new();
    for members in by_key.values() {
        let mut distinct: Vec<usize> = Vec::new();
        for &index in members {
            let url = &games[index].url;
            if !url.is_empty() && distinct.iter().any(|&other| &games[other].url == url) {
                same_url_copies += 1;
            } else {
                distinct.push(index);
            }
        }
        if distinct.len() < 2 {
            continue;
        }
        let first = &games[distinct[0]];
        let Ok((_, plies)) = first.outcome else {
            continue;
        };
        let same_players = distinct
            .iter()
            .all(|&index| games[index].white == first.white && games[index].black == first.black);
        let class = if same_players {
            "same players"
        } else {
            "different players"
        };
        let bucket = length_bucket(plies);
        let entry = shared.entry((bucket, class)).or_default();
        entry.0 += 1;
        entry.1 += distinct.len();
        let list = examples.entry((bucket, class)).or_default();
        if list.len() < 3 {
            let urls: Vec<&str> = distinct
                .iter()
                .take(3)
                .map(|&index| games[index].url.as_str())
                .collect();
            list.push(format!(
                "{} - {}, {plies} plies: {}",
                first.white,
                first.black,
                urls.join(" ")
            ));
        }
    }
    println!("same GameURL stored in several files: {same_url_copies}");
    println!("keys shared by several distinct games (keys, games):");
    for ((bucket, class), (keys, members)) in &shared {
        println!("  {bucket}, {class}: {keys} keys, {members} games");
        for example in &examples[&(*bucket, *class)] {
            println!("      {example}");
        }
    }
}
