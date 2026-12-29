//! Perft against published counts: the positions of the Chess Programming Wiki and Martin Sedlak's suite, read from EPD fixtures whose `Dn` operations hold the count at depth `n` and whose `c0` names the source.
//!
//! Release builds (`just perft`) check every count; debug builds (`just test`) those of at most 2,000,000 nodes, which keep them quick. Each position runs on its own thread.

#![expect(
    clippy::panic,
    clippy::unwrap_used,
    reason = "the helpers of these tests fail them by panicking, as the tests themselves do"
)]

use std::thread;

use lucena::{Epd, Position};
use lucena_conformance::perft;

/// The largest count checked: every count in release builds, the small ones in debug builds.
const BUDGET: u64 = if cfg!(debug_assertions) { 2_000_000 } else { u64::MAX };

/// A published position: its record, and the counts to check as (depth, nodes).
struct Case {
    record: String,
    position: Position,
    counts: Vec<(u32, u64)>,
}

/// The cases of a fixture: one per line, each count from a `Dn` operation.
fn cases(fixture: &str) -> Vec<Case> {
    fixture
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let epd = Epd::parse(line).unwrap_or_else(|error| panic!("{line}: {error}"));
            let position = Position::from_setup(*epd.setup()).unwrap_or_else(|error| panic!("{line}: {error}"));
            let counts = epd
                .operations()
                .iter()
                .filter_map(|operation| {
                    let depth = operation.opcode().strip_prefix('D')?.parse().ok()?;
                    let nodes = operation.operands().first()?.parse().ok()?;
                    Some((depth, nodes))
                })
                .filter(|&(_, nodes)| nodes <= BUDGET)
                .collect();
            Case {
                record: line.to_owned(),
                position,
                counts,
            }
        })
        .collect()
}

/// Runs every case of `fixture` on its own thread, and fails with every count that differs.
fn check(fixture: &str) {
    let cases = cases(fixture);
    assert!(!cases.is_empty());
    let mismatches: Vec<String> = thread::scope(|scope| {
        let handles: Vec<_> = cases
            .iter()
            .map(|case| {
                scope.spawn(move || {
                    case.counts
                        .iter()
                        .filter_map(|&(depth, expected)| {
                            let found = perft(&case.position, depth);
                            (found != expected)
                                .then(|| format!("{}: depth {depth}, {found} instead of {expected}", case.record))
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles.into_iter().flat_map(|handle| handle.join().unwrap()).collect()
    });
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}

#[test]
fn the_chess_programming_wiki_positions_have_their_published_counts() {
    check(include_str!("fixtures/perft-chess-programming-wiki.epd"));
}

#[test]
fn martin_sedlaks_positions_have_their_published_counts() {
    check(include_str!("fixtures/perft-sedlak.epd"));
}
