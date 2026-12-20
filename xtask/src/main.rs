//! The repository's own tooling, run as `cargo run --package xtask -- <command>`, or through the `Justfile`.
//!
//! `audit` measures the workspace with tools and scores it with fixed thresholds; `audit --rules-only` runs the rule checks alone, as the pre-commit hook does. `docs/audit.md` describes both.

mod audit;
mod commands;
mod documents;
mod duplication;
mod report;
mod rules;
mod score;
mod source;
mod workspace;

use std::process::ExitCode;

const USAGE: &str = "usage: xtask audit [--date YYYY-MM-DD] [--skip-advisories] [--rules-only [--files FILE…]]";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let result = match arguments.split_first() {
        Some((command, rest)) if command == "audit" => audit::run(rest),
        _ => Err(USAGE.to_owned()),
    };
    result.unwrap_or_else(|message| {
        eprintln!("xtask: {message}");
        ExitCode::FAILURE
    })
}
