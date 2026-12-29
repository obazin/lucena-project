# lucena-project

The Rust workspace of [lucena](lucena/README.md), chess rules for standard chess, MIT-licensed. Each crate is a folder at the root.

## Crates

| Crate | What it is |
|---|---|
| `lucena` | The core: squares, bitboards, the board, positions, legal moves, FEN and EPD, SAN, UCI, Zobrist hashes. No dependency. |
| `edwards` | A streaming PGN reader calling a visitor for each tag, move, comment, variation and result. |
| `aron` | Strategic features of a position: open files, passed and isolated pawns, weak squares, outposts, material counts. Not published yet. |
| `lucena-conformance` | Not published: perft and differential tests against other chess libraries. |
| `xtask` | Not published: the workspace's tooling, the deterministic audit and the search of the magic numbers of the slider attack tables. |

lucena's documents are in `lucena/docs/`, its changes in `lucena/CHANGELOG.md`.

## Developing

Everything runs inside the dev shell (`direnv allow`, or `nix develop`), which pins the toolchain through rust-projects. `just --list` shows the commands; `just check` runs every gate, `just audit` scores the codebase (`docs/audit.md`).

## Licence

MIT, see `LICENSE`.
