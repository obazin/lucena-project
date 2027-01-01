//! How long a PGN file takes to open, then to be read by one reader and by several threads with a visitor that counts its moves.
//!
//! ```text
//! cargo run --release --example bench_reading -- ~/Documents/BigDB.pgn
//! ```
//!
//! Each figure is the shortest of four runs, the file then being in the system's cache.

#![expect(clippy::expect_used, reason = "a benchmark run by hand: it stops on any failure")]

use std::num::NonZeroUsize;
use std::time::{Duration, Instant};

use edwards::{Control, Reader, Visitor};
use lucena::San;
use luigi::PgnFile;
use luigi::dispatcher::DispatchOptions;
use luigi::parallel_reader::read_chunks;

/// Counts the games and their moves.
#[derive(Default)]
struct Count {
    games: usize,
    moves: usize,
}

impl Visitor<'_> for Count {
    type Output = ();

    fn san(&mut self, _: San, _: &[u8]) -> Control {
        self.moves += 1;
        Control::Continue
    }

    fn end_game(&mut self) {
        self.games += 1;
    }
}

/// The shortest of four runs of `work`, and what the last one gives.
fn shortest<Output>(mut work: impl FnMut() -> Output) -> (Duration, Output) {
    let mut run = || {
        let start = Instant::now();
        let output = work();
        (start.elapsed(), output)
    };
    let (mut best, mut output) = run();
    for _ in 0..3 {
        let (time, next) = run();
        best = best.min(time);
        output = next;
    }
    (best, output)
}

fn main() {
    let path = std::env::args().nth(1).expect("the path of a PGN file");
    let (time, file) = shortest(|| PgnFile::open(&path).expect("a file that opens"));
    let text = file.as_bytes();
    println!("{} bytes opened in {time:?}", text.len());
    let (time, count) = shortest(|| {
        let mut count = Count::default();
        let mut reader = Reader::new(text);
        while reader.read_game(&mut count).is_some() {}
        count
    });
    println!("one reader: {time:?}, {} games, {} moves", count.games, count.moves);
    for threads in [1, 4, 8, 12] {
        let options = DispatchOptions::default().with_threads(NonZeroUsize::new(threads).expect("not zero"));
        let (time, count) = shortest(|| {
            read_chunks(text, options, |games| {
                let mut count = Count::default();
                while games.read_game(&mut count).is_some() {}
                count
            })
            .into_iter()
            .fold(Count::default(), |sum, chunk| Count {
                games: sum.games + chunk.games,
                moves: sum.moves + chunk.moves,
            })
        });
        println!(
            "{threads} threads: {time:?}, {} games, {} moves",
            count.games, count.moves
        );
    }
}
