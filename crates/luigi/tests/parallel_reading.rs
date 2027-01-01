//! The games several threads read are those one reader reads from the start of the text to its end: every call to the visitor is the same, at the same place, whatever the size of the chunks and the number of threads.

use std::num::NonZeroUsize;

use edwards::{Control, GameResult, Nag, PgnError, Reader, Visitor};
use lucena::San;
use luigi::dispatcher::DispatchOptions;
use luigi::parallel_reader::read_chunks;

mod inputs;

use inputs::{FIXTURES, INPUTS, mutated};

/// The number of mutated inputs.
const MUTATIONS: usize = 20_000;

/// Writes every call down, the slices by their place in the text.
struct Trace<'input> {
    input: &'input [u8],
    /// Where the offsets of the faults are counted from.
    base: usize,
    calls: Vec<String>,
}

impl<'input> Trace<'input> {
    const fn new(input: &'input [u8], base: usize) -> Self {
        Trace {
            input,
            base,
            calls: Vec::new(),
        }
    }

    fn place(&self, part: &[u8]) -> String {
        let start = part.as_ptr().addr() - self.input.as_ptr().addr();
        format!("{start}..{}", start + part.len())
    }

    fn write(&mut self, call: String) -> Control {
        self.calls.push(call);
        Control::Continue
    }
}

impl<'input> Visitor<'input> for Trace<'input> {
    type Output = ();

    fn begin_tags(&mut self) -> Control {
        self.write("game".to_owned())
    }

    fn tag(&mut self, name: &'input [u8], value: &'input [u8]) -> Control {
        self.write(format!("tag {} {}", self.place(name), self.place(value)))
    }

    fn begin_movetext(&mut self) -> Control {
        self.write("movetext".to_owned())
    }

    fn comment(&mut self, comment: &'input [u8]) -> Control {
        self.write(format!("comment {}", self.place(comment)))
    }

    fn san(&mut self, san: San, token: &'input [u8]) -> Control {
        self.write(format!("san {san} {}", self.place(token)))
    }

    fn nag(&mut self, nag: Nag) -> Control {
        self.write(format!("nag {nag:?}"))
    }

    fn begin_variation(&mut self) -> Control {
        self.write("(".to_owned())
    }

    fn end_variation(&mut self) -> Control {
        self.write(")".to_owned())
    }

    fn result(&mut self, result: GameResult) -> Control {
        self.write(format!("result {result:?}"))
    }

    fn error(&mut self, error: PgnError) -> Control {
        self.write(format!("error {:?} {}", error.kind(), self.base + error.offset()))
    }

    fn end_game(&mut self) {
        self.calls.push("end".to_owned());
    }
}

fn read_alone(input: &[u8]) -> Vec<String> {
    let mut trace = Trace::new(input, 0);
    let mut reader = Reader::new(input);
    while reader.read_game(&mut trace).is_some() {}
    trace.calls
}

#[expect(clippy::unwrap_used, reason = "a test helper: a zero size is a failed test")]
fn options(chunk_bytes: usize, threads: usize) -> DispatchOptions {
    DispatchOptions::default()
        .with_chunk_bytes(NonZeroUsize::new(chunk_bytes).unwrap())
        .with_threads(NonZeroUsize::new(threads).unwrap())
}

fn check(input: &[u8], sizes: &[(usize, usize)]) {
    let alone = read_alone(input);
    for &(chunk_bytes, threads) in sizes {
        let chunks = read_chunks(input, options(chunk_bytes, threads), |games| {
            let mut trace = Trace::new(input, games.base());
            while games.read_game(&mut trace).is_some() {}
            trace.calls
        });
        assert_eq!(
            chunks.concat(),
            alone,
            "chunks of {chunk_bytes}, {threads} threads: {}",
            input.escape_ascii()
        );
    }
}

#[test]
fn the_calls_are_the_reader_s_whatever_the_chunks() {
    for input in FIXTURES.into_iter().chain(INPUTS).chain([&b""[..], b"\n\n"]) {
        check(input, &[(1, 1), (1, 4), (40, 3), (1 << 20, 2)]);
    }
}

#[test]
fn the_calls_of_mutated_inputs_are_the_reader_s() {
    for input in mutated(MUTATIONS) {
        check(&input, &[(1, 1), (30, 1)]);
    }
}

#[test]
fn a_text_is_read_in_several_chunks() {
    let input = b"[Event \"A\"]\n\n1. e4 *\n\n".repeat(100);
    let counts = read_chunks(&input, options(200, 4), |games| {
        let mut count = 0;
        while games.read_game(&mut Trace::new(&input, 0)).is_some() {
            count += 1;
        }
        count
    });
    assert!(counts.len() > 5, "{counts:?}");
    assert_eq!(counts.iter().sum::<usize>(), 100);
}

#[test]
fn a_game_is_read_again_and_its_movetext_given() {
    let input = b"[Event \"A\"]\n\n1. e4 *\n\n[Event \"B\"]\n\n1. d4 1-0\n";
    let found = read_chunks(input, options(1 << 20, 1), |games| {
        let mut trace = Trace::new(input, games.base());
        assert_eq!(games.movetext(), b"");
        assert!(games.read_game_again(&mut trace).is_none());
        games.read_game(&mut trace);
        let first = std::mem::take(&mut trace.calls);
        assert_eq!(games.movetext(), b"\n\n1. e4 *\n\n");
        games.read_game_again(&mut trace);
        assert_eq!(trace.calls, first);
        assert_eq!(games.movetext(), b"\n\n1. e4 *\n\n");
        games.read_game(&mut trace);
        games.movetext().to_vec()
    });
    assert_eq!(found, [b"\n\n1. d4 1-0\n"]);
}

/// Closed comments that end the text belong to no game, and change nothing of the last one.
#[test]
fn the_last_game_stays_the_last_one_past_the_end() {
    let input = b"[Event \"A\"]\n\n1. e4 *\n{end}\n";
    let again = read_chunks(input, options(1 << 20, 1), |games| {
        while games.read_game(&mut Trace::new(input, 0)).is_some() {}
        assert_eq!(games.movetext(), b"\n\n1. e4 *\n");
        let mut trace = Trace::new(input, games.base());
        assert!(games.read_game_again(&mut trace).is_some());
        assert!(games.read_game(&mut Trace::new(input, 0)).is_none());
        trace.calls
    });
    assert_eq!(again, [read_alone(input)]);

    let input = b"{only}";
    read_chunks(input, options(1 << 20, 1), |games| {
        assert!(games.read_game(&mut Trace::new(input, 0)).is_none());
        assert_eq!(games.movetext(), b"");
        assert!(games.read_game_again(&mut Trace::new(input, 0)).is_none());
    });
}

/// Games whose `Event` tag is not their first: a chunk guessed wrong starts at one.
static SITE_FIRST: &[u8] =
    b"[Site \"s\"]\n[Event \"A\"]\n[Site \"t\"]\n[Event \"B\"]\n[Site \"u\"]\n[Event \"C\"]\n\n1. d4 *\n";

#[test]
fn a_panic_over_a_chunk_guessed_wrong_is_not_raised() {
    for threads in [1, 3] {
        let counts = read_chunks(SITE_FIRST, options(1, threads), |games| {
            let mut count = 0;
            loop {
                let mut trace = Trace::new(SITE_FIRST, games.base());
                if games.read_game(&mut trace).is_none() {
                    return count;
                }
                let name = trace.calls.get(1).cloned().unwrap_or_default();
                let start: usize = name
                    .trim_start_matches("tag ")
                    .split("..")
                    .next()
                    .and_then(|start| start.parse().ok())
                    .unwrap_or_default();
                assert!(SITE_FIRST[start..].starts_with(b"Site"), "no game starts here");
                count += 1;
            }
        });
        assert_eq!(counts.iter().sum::<usize>(), 3, "{threads} threads");
    }
}

#[test]
fn a_panic_over_a_game_is_raised() {
    let input = b"[Event \"A\"]\n\n1. e4 *\n\n".repeat(20);
    for threads in [1, 3] {
        let caught = std::panic::catch_unwind(|| {
            read_chunks(&input, options(50, threads), |games| {
                while games.read_game(&mut Trace::new(&input, 0)).is_some() {}
                assert!(games.base() < 100, "a chunk refused");
            })
        });
        assert!(caught.is_err(), "{threads} threads");
    }
}
