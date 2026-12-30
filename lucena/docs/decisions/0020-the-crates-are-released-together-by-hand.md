# 0020: The crates are released together, by hand

Date: 2026-12-30. Status: accepted. Supersedes decision 0016 on `luigi` staying out of the first release.

## Context

`lucena`, `edwards` and `luigi` are built and tested as one workspace, and each takes the types of the one before it in its API. There is no CI. Programs store some of what the crates give: hashes, FENs, moves as text.

## Decision

- The first release is 0.1.0 of `lucena`, `edwards` and `luigi`. `lucena-conformance`, `xtask` and `lucena/fuzz/` are never published.
- The three crates share one version, `[workspace.package]` in `Cargo.toml`, and are released together, even when one of them has not changed.
- A release is an annotated tag `v<version>` on `main`. It is made by hand, following `lucena/docs/releasing.md`, after a dry run of publishing (`just publish-check`). `cargo publish --workspace` takes the crates in the order `lucena`, `edwards`, `luigi`.
- `rust-version` is the toolchain the dev shell pins, the only one the gates run.
- What `.claude/rules/frozen-values.md` lists is frozen from 0.1.0.
- A release's audit has no dimension below that of the last audit before its milestone.

## Consequences

- A program that takes several of the crates takes one version of each, and their types agree.
- A breaking change to one crate bumps the minor version of all three while they are below 1.0.
- A program needs a recent Rust: raising the pin raises what the next release asks for, which `lucena/CHANGELOG.md` says.
