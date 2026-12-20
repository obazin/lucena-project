//! Conformance suites for judith, run as this crate's integration tests: perft, and differential tests against other chess libraries.
//!
//! This crate is never published. It is the only member allowed to depend on `shakmaty` and `pgn-reader`, GPL-licensed, as dev-dependencies, to compare judith's outputs with theirs (`.claude/rules/clean-room.md`); judith itself never does.
