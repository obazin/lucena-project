# Clean room

judith is MIT-licensed so that any program can depend on it whatever its own licence (`docs/decisions/0001-scope-and-licence.md`). Its code must not derive from shakmaty or pgn-reader, both GPL-3.0.

## Mandatory

- Behaviour comes from public specifications: the FIDE Laws of Chess, the PGN standard, the FEN, EPD and UCI descriptions, the PolyGlot book format, the Chess Programming Wiki; and from what shakmaty and pgn-reader do, observed as outputs in differential tests and read in their published API documentation, for names and signatures only.
- Ideas and code from MIT, Apache-2.0 or BSD projects may be used; each such project is listed in `NOTICE.md`, and copied code keeps its copyright line.
- shakmaty and pgn-reader appear only in `crates/judith-conformance/`, as dev-dependencies of differential tests; the audit's clean-room check and `deny.toml` enforce it.
- A new dependency of a published crate passes `cargo deny check licenses` before it is committed.

## Forbidden

- Reading the source of shakmaty or pgn-reader (in the cargo registry, on GitHub, in a vendored copy) while working on judith, or bringing it into a session.
- Translating or paraphrasing their code, tests or comments.
- A copyleft dependency in `judith` or `judith-pgn`, even optional.
