# 0001: MIT, standard chess only, independent of its users

Date: 2026-12-20. Status: accepted.

## Context

lucena is a chess rules library meant to be the base of other programs, some of them distributed under licences that forbid copyleft dependencies.

## Decision

- lucena is MIT-licensed, and so is every crate it publishes; no dependency of a published crate is copyleft (`deny.toml`).
- Its code is written in a clean room, never derived from GPL-licensed chess libraries (`.claude/rules/clean-room.md`).
- It covers standard chess only. Variants and Chess960 will never be added.
- It knows nothing of the programs that use it: no document, comment, test, fixture or identifier names them. Dependencies go one way: they know lucena, lucena does not know them (`.claude/rules/independence.md`).

## Consequences

- Castling and FEN keep their standard forms, which simplifies the board and the notation.
- Conformance suites that belong to a user of lucena run in that user's repository, against lucena; lucena's own suites rest on public references and on differential tests.
