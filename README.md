# lucena

Chess rules for standard chess, in Rust: bitboards, legal move generation, FEN, SAN and UCI notation, Zobrist hashing, and a streaming PGN reader. MIT-licensed.

Its licence lets any program depend on it, whatever its own licence. It covers standard chess only: no variants and no Chess960.

## Status

`lucena` holds the core types, the board and its attack tables, FEN and EPD read and written, validated positions (milestone 2), and legal moves, play and the outcome of a game, faster than shakmaty and chess on perft (milestone 3, `docs/performance.md`), and UCI and SAN moves read, written and converted, faster than shakmaty (milestone 4), and the PolyGlot Zobrist hash of a position, kept and updated as moves are played, faster than shakmaty (milestone 5). `lucena-pgn` reads PGN games one after the other from a byte slice, in place and without allocating, calling a visitor for each tag, move, NAG, comment, variation and result, and replays a game's main line into lucena's moves and positions, faster than pgn-reader with shakmaty (milestone 6). The first release comes next. `docs/roadmap.md` lists the milestones.

## Crates

| Crate | What it is |
|---|---|
| `crates/lucena` | The core: squares, bitboards, the board, positions, legal moves, FEN and EPD, SAN, UCI, Zobrist hashes. No dependency. |
| `crates/lucena-pgn` | A streaming PGN reader calling a visitor for each tag, move, comment, variation and result. |
| `crates/lucena-conformance` | Not published: perft and differential tests against other chess libraries. |
| `xtask` | Not published: the repository's tooling, the deterministic audit and the search of the magic numbers of the slider attack tables. |

## Developing

Everything runs inside the dev shell (`direnv allow`, or `nix develop`), which pins the toolchain through rust-projects. `just --list` shows the commands; `just check` runs every gate, `just audit` scores the codebase (`docs/audit.md`).

## Documentation

| Document | What it holds |
|---|---|
| `docs/design.md` | The architecture and the choices behind it |
| `docs/scope.md` | What lucena provides, and what it leaves out |
| `docs/roadmap.md` | The milestones |
| `docs/decisions/` | The decisions that shape lucena, one file each |
| `docs/performance.md` | How speed is measured, and the figures |
| `docs/audit.md` | The deterministic audit |
| `NOTICE.md` | The projects lucena takes ideas or code from |

## Licence

MIT, see `LICENSE`.
