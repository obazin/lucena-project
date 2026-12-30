# 0016: luigi holds the tools around PGN files

Date: 2026-12-30. Status: accepted.

## Context

`edwards` reads the games of a byte slice it is given, in place, and opens nothing. A program that imports PGN files needs more around it: files are often not UTF-8, they hold millions of games, and reading them on one thread wastes the others.

## Decision

- A crate of the workspace, `luigi`, on `edwards`: a file opened as UTF-8 whatever its encoding, a slicer of a chunk into games, a dispatcher of chunks across threads, the raw tags of each game, and an import giving batches of games with their tags and raw movetext.
- It is a crate and not a feature of `edwards`: it opens files, maps them into memory, starts threads and allocates what it returns, none of which the reader does.
- `.claude/rules/performance.md` does not cover it. Its one `unsafe` block maps a file into memory, with the reason at the call.
- It is not published with the first release until that is decided.

## Consequences

- `edwards` keeps reading bytes without allocating, with lucena as its only dependency by default.
- `luigi` depends on `bstr`, `chardetng`, `encoding_rs`, `memmap2` and `thiserror`, all under licences `deny.toml` allows.
- A file that is already UTF-8 is not copied; another is decoded once, in memory.
