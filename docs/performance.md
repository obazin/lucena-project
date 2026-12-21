# Performance

## What is measured

The hot paths of `.claude/rules/performance.md`: legal move generation, `play`, legality checks, Zobrist hashing, SAN and UCI conversion, and PGN reading. Each is measured with criterion benchmarks: those of each crate's `benches` directory for judith alone, and a comparison bench in `crates/judith-conformance/` running the same work on judith, shakmaty and chess on the same machine.

## How

`just bench` runs every benchmark in release mode with fat LTO. A figure is recorded with the machine, the commit and the toolchain; a comparison is only made between figures of one machine.

## Figures

No criterion benchmark exists yet: the first lands with milestone 3's comparison with shakmaty and chess (`docs/roadmap.md`).

`just perft`, every published count of `crates/judith-conformance/tests/fixtures/` (about 17 billion leaves, counted in bulk, one thread per position): 31.5 s of tests, 44 s with the build, on an AMD Ryzen 7 7840HS, commit abc0fd8, rustc 1.99.0.
