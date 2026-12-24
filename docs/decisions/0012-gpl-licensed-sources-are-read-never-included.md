# 0012: GPL-licensed sources are read for research, never included

Date: 2026-12-24. Status: accepted. Supersedes the clean-room point of decision 0001; the rest of 0001 stands.

## Context

Decision 0001 has judith written in a clean room, and its rule forbade reading the source of shakmaty or pgn-reader at all. That is stricter than their licence: the GPL governs copying a work and distributing what is based on it, not reading it. The ban also costs something: a difference found by a differential test or a benchmark can only be explained by guessing from outputs.

## Decision

- The source of any library, GPL-licensed ones included, may be read for research: to explain a difference, to understand an algorithm, to compare designs.
- No source of a GPL-licensed project is included in this repository: no code, test, comment or table, copied as it is or with only the names or the wording changed, since a reworded copy is still a copy.
- GPL-licensed crates stay dev-dependencies of `judith-conformance` alone, and no published crate depends on one (`deny.toml`).

## Consequences

- judith no longer claims to be written in a clean room: what keeps it free of the GPL is that its code is its own, which a comparison of the sources can show, and not that the other sources were never seen.
- What judith does is still justified by the public specifications and checked against independent references, not by another library's code.
- The rule is `.claude/rules/clean-room.md`; the audit's mechanical check, on dependencies, is unchanged.
