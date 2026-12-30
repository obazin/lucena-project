# 0021: The released crates are in crates/

Date: 2026-12-30. Status: accepted.

## Context

The workspace holds three crates that programs depend on, and a conformance crate, fuzz targets and tooling that serve them. The documents, the changelog and the fuzz targets are about all three crates.

## Decision

- `crates/` holds the released crates, `lucena`, `edwards` and `luigi`, and nothing else.
- `lucena-conformance/`, `xtask/` and `fuzz/` are at the root. `lucena-conformance` is the only place a GPL-licensed crate appears, so nothing in `crates/` ever names one.
- What the crates share is at the root too: `docs/`, with the decisions, and `CHANGELOG.md`. A crate's folder holds its README, its licence and what is its own: `crates/edwards/docs/main-line.md`, `crates/lucena/NOTICE.md`.

## Consequences

- Someone who opens the repository sees what it offers apart from what keeps it right.
- A program that depends on a crate by git is not affected: cargo finds a crate by its name, not its folder.
- The packages of `edwards` and `luigi` do not hold the changelog, nor does that of `lucena`: their READMEs link to it.
