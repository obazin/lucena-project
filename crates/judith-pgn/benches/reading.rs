//! Benchmarks of judith-pgn's hot paths (`docs/performance.md`): the corpus of 14,280 games read with a visitor touching every event, its tags read and its movetexts skipped, and its main lines replayed.
//!
//! `just bench` runs them with the bench profile; the comparison with pgn-reader lives in `crates/judith-conformance/benches/comparison.rs`.

use std::hint::black_box;

use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use judith::{Move, Position, San};
use judith_pgn::{Control, GameResult, Nag, PgnError, Reader, Replay, ReplayHandler, Visitor};

/// The corpus of the conformance tests: 14,280 games of FIDE events (`crates/judith-conformance/tests/fixtures/README.md`).
const CORPUS: &[u8] = include_bytes!("../../judith-conformance/tests/fixtures/sample.pgn");

/// The number of games of the corpus.
const CORPUS_GAMES: u64 = 14_280;

/// What a reading gave its visitor, counted.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
struct Counts {
    games: u64,
    tags: u64,
    tag_bytes: u64,
    moves: u64,
    nags: u64,
    comments: u64,
    variations: u64,
    results: u64,
    faults: u64,
}

/// A visitor touching every event of every game, and counting it.
#[derive(Default)]
struct Counting {
    counts: Counts,
}

fn length(bytes: &[u8]) -> u64 {
    u64::try_from(bytes.len()).unwrap_or(u64::MAX)
}

impl<'input> Visitor<'input> for Counting {
    type Output = ();

    fn tag(&mut self, name: &'input [u8], value: &'input [u8]) -> Control {
        self.counts.tags += 1;
        self.counts.tag_bytes += length(name) + length(value);
        Control::Continue
    }

    fn comment(&mut self, _comment: &'input [u8]) -> Control {
        self.counts.comments += 1;
        Control::Continue
    }

    fn san(&mut self, san: San, _token: &'input [u8]) -> Control {
        black_box(san);
        self.counts.moves += 1;
        Control::Continue
    }

    fn nag(&mut self, nag: Nag) -> Control {
        black_box(nag);
        self.counts.nags += 1;
        Control::Continue
    }

    fn begin_variation(&mut self) -> Control {
        self.counts.variations += 1;
        Control::Continue
    }

    fn result(&mut self, result: GameResult) -> Control {
        black_box(result);
        self.counts.results += 1;
        Control::Continue
    }

    fn error(&mut self, error: PgnError) -> Control {
        black_box(error);
        self.counts.faults += 1;
        Control::Continue
    }

    fn end_game(&mut self) {
        self.counts.games += 1;
    }
}

/// Every event of `input`, counted.
fn tokenize(input: &[u8]) -> Counts {
    let mut reader = Reader::new(input);
    let mut visitor = Counting::default();
    while reader.read_game(&mut visitor).is_some() {}
    visitor.counts
}

/// A visitor touching every tag and skipping every movetext, counting the games and the tags.
#[derive(Default)]
struct SkippingMovetexts {
    counts: Counts,
}

impl<'input> Visitor<'input> for SkippingMovetexts {
    type Output = ();

    fn tag(&mut self, name: &'input [u8], value: &'input [u8]) -> Control {
        self.counts.tags += 1;
        self.counts.tag_bytes += length(name) + length(value);
        Control::Continue
    }

    fn begin_movetext(&mut self) -> Control {
        Control::Skip
    }

    fn end_game(&mut self) {
        self.counts.games += 1;
    }
}

/// The games and the tags of `input`, counted, its movetexts skipped.
fn skip_movetexts(input: &[u8]) -> Counts {
    let mut reader = Reader::new(input);
    let mut visitor = SkippingMovetexts::default();
    while reader.read_game(&mut visitor).is_some() {}
    visitor.counts
}

/// A replay handler counting the moves played, and giving each game's final position.
#[derive(Default)]
struct Playing {
    moves: u64,
}

impl ReplayHandler<'_> for Playing {
    type Output = Position;

    fn chess_move(&mut self, _position: &Position, chess_move: Move, _san: San) -> Control {
        black_box(chess_move);
        self.moves += 1;
        Control::Continue
    }

    fn end_game(&mut self, position: &Position, _result: Option<GameResult>) -> Position {
        *position
    }
}

/// The number of games of `input` and of the main-line moves played.
fn replay(input: &[u8]) -> (u64, u64) {
    let mut reader = Reader::new(input);
    let mut replay = Replay::new(Playing::default());
    let mut games = 0;
    while let Some(position) = reader.read_game(&mut replay) {
        black_box(position);
        games += 1;
    }
    (games, replay.handler().moves)
}

fn tokenizing(criterion: &mut Criterion) {
    let counts = tokenize(CORPUS);
    assert_eq!(counts.games, CORPUS_GAMES, "games of the corpus");
    assert_eq!(counts.faults, 0, "faults in the corpus");
    let mut group = criterion.benchmark_group("tokenizing");
    group.sample_size(20);
    group.throughput(Throughput::Bytes(length(CORPUS)));
    group.bench_function("corpus", |bencher| bencher.iter(|| tokenize(black_box(CORPUS))));
    group.finish();
}

fn skipping(criterion: &mut Criterion) {
    let read = tokenize(CORPUS);
    let skipped = skip_movetexts(CORPUS);
    assert_eq!(
        (skipped.games, skipped.tags, skipped.tag_bytes),
        (read.games, read.tags, read.tag_bytes),
        "games and tags of the corpus"
    );
    let mut group = criterion.benchmark_group("skipping");
    group.sample_size(20);
    group.throughput(Throughput::Bytes(length(CORPUS)));
    group.bench_function("corpus", |bencher| bencher.iter(|| skip_movetexts(black_box(CORPUS))));
    group.finish();
}

fn replaying(criterion: &mut Criterion) {
    let (games, moves) = replay(CORPUS);
    assert_eq!(games, CORPUS_GAMES, "games of the corpus");
    let read = tokenize(CORPUS).moves;
    assert!(moves > 0 && moves <= read, "{moves} moves played of the {read} read");
    let mut group = criterion.benchmark_group("replaying");
    group.sample_size(10);
    group.throughput(Throughput::Bytes(length(CORPUS)));
    group.bench_function("corpus", |bencher| bencher.iter(|| replay(black_box(CORPUS))));
    group.finish();
}

criterion_group!(benches, tokenizing, skipping, replaying);
criterion_main!(benches);
