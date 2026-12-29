# lucena

Chess rules for standard chess, in Rust: bitboards, legal move generation, FEN, SAN and UCI notation, Zobrist hashing, and a streaming PGN reader. MIT-licensed.

Its licence lets any program depend on it, whatever its own licence. It covers standard chess only: no variants and no Chess960.

## Status

`lucena` holds the core types, the board and its attack tables, FEN and EPD read and written, validated positions (milestone 2), and legal moves, play and the outcome of a game, faster than shakmaty and chess on perft (milestone 3, `lucena/docs/performance.md`), and UCI and SAN moves read, written and converted, faster than shakmaty (milestone 4), and the PolyGlot Zobrist hash of a position, kept and updated as moves are played, faster than shakmaty (milestone 5). `lucena-pgn` reads PGN games one after the other from a byte slice, in place and without allocating, calling a visitor for each tag, move, NAG, comment, variation and result, and replays a game's main line into lucena's moves and positions, faster than pgn-reader with shakmaty (milestone 6). The first release comes next. `lucena/docs/roadmap.md` lists the milestones.

## Documentation

| Document | What it holds |
|---|---|
| `lucena/docs/design.md` | The architecture and the choices behind it |
| `lucena/docs/scope.md` | What lucena provides, and what it leaves out |
| `lucena/docs/roadmap.md` | The milestones |
| `lucena/docs/decisions/` | The decisions that shape lucena, one file each |
| `lucena/docs/performance.md` | How speed is measured, and the figures |
| `lucena/NOTICE.md` | The projects lucena takes ideas or code from |

## Licence

MIT, see `LICENSE`.
