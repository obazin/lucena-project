//! Conformance suites for judith, run as this crate's integration tests: perft, and differential tests against other chess libraries.
//!
//! This crate is never published. It is the only member allowed to depend on `shakmaty` and `pgn-reader`, GPL-licensed, as dev-dependencies, to compare judith's outputs with theirs (`.claude/rules/clean-room.md`); judith itself never does.

use judith::Position;

/// The number of move sequences of `depth` moves from `position`: perft, whose counts for published positions check move generation and play together (Chess Programming Wiki, "Perft").
///
/// The last level is counted in bulk, by the length of the legal move list, without playing its moves. Depth 0 counts the position itself.
///
/// ```
/// use judith::Position;
/// use judith_conformance::perft;
///
/// assert_eq!(perft(&Position::starting(), 2), 400);
/// ```
#[must_use]
pub fn perft(position: &Position, depth: u32) -> u64 {
    let moves = position.legal_moves();
    match depth {
        0 => 1,
        1 => u64::try_from(moves.len()).unwrap_or(u64::MAX),
        _ => moves
            .iter()
            .map(|chess_move| perft(&position.play_unchecked(*chess_move), depth - 1))
            .sum(),
    }
}
