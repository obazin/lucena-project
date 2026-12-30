//! The repository's own tooling, run as `cargo run --package xtask -- <command>`, or through the `Justfile`.
//!
//! `audit` measures the workspace with tools and scores it with fixed thresholds; `audit --rules-only` runs the rule checks alone, as the pre-commit hook does. `docs/audit.md` describes both. `magics` searches the magic numbers of lucena's slider attack tables and writes them to `crates/lucena/src/attacks/magic_numbers.rs`. `performance` compares the instructions of the hot paths with those of an earlier revision (`docs/performance.md`).

mod audit;
mod commands;
mod documents;
mod duplication;
mod magic_numbers;
mod performance;
mod report;
mod rules;
mod score;
mod source;
mod workspace;

use std::process::ExitCode;

const USAGE: &str = "usage: xtask audit [--date YYYY-MM-DD] [--skip-advisories] [--no-regression] [--rules-only [--files FILE…]] | xtask magics | xtask performance REVISION";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let result = match arguments.split_first() {
        Some((command, rest)) if command == "audit" => audit::run(rest),
        Some((command, rest)) if command == "magics" => magic_numbers::run(rest),
        Some((command, rest)) if command == "performance" => performance::run(rest),
        _ => Err(USAGE.to_owned()),
    };
    result.unwrap_or_else(|message| {
        eprintln!("xtask: {message}");
        ExitCode::FAILURE
    })
}
