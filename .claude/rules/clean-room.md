# GPL-licensed sources

lucena is MIT-licensed so that any program can depend on it whatever its own licence (`lucena/docs/decisions/0001-scope-and-licence.md`). shakmaty and pgn-reader are both GPL-3.0: their sources may be read for research, and are never included in lucena (`lucena/docs/decisions/0012-gpl-licensed-sources-are-read-never-included.md`).

## Mandatory

- What lucena does is justified by public specifications: the FIDE Laws of Chess, the PGN standard, the FEN, EPD and UCI descriptions, the PolyGlot book format, the Chess Programming Wiki; and by what other libraries output in differential tests.
- Reading the source of any library, shakmaty and pgn-reader included, is allowed for research: to explain a difference in a differential test or a benchmark, to understand an algorithm, to compare designs. lucena's code is then written for lucena's own design.
- Ideas and code from MIT, Apache-2.0 or BSD projects may be used; each such project is listed in `lucena/NOTICE.md`, and copied code keeps its copyright line.
- shakmaty and pgn-reader appear as dependencies only in `lucena-conformance/`, as dev-dependencies of differential tests; the audit's clean-room check and `deny.toml` enforce it.
- Each library crate holds a copy of the root's `LICENSE`, since `cargo package` takes only the files of the crate's folder; the audit checks that the copies are the same.
- A new dependency of a published crate passes `cargo deny check licenses` before it is committed.

## Forbidden

- Including source of shakmaty, pgn-reader or any other GPL-licensed project in this repository: its code, tests, comments or tables, copied as they are or with only the names or the wording changed.
- A copyleft dependency in `lucena`, `edwards` or `luigi`, even optional.
