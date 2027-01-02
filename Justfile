# The workspace's commands. Run them inside the dev shell (direnv or nix develop).

# List the recipes.
default:
    @just --list

# Every gate of .claude/rules/quality-gates.md.
check: fmt-check clippy test fuzz-check doc-check deny

# Format every member, and the fuzz targets.
fmt:
    cargo fmt --all
    cargo fmt --manifest-path fuzz/Cargo.toml

# Check the formatting without changing a file.
fmt-check:
    cargo fmt --all --check
    cargo fmt --manifest-path fuzz/Cargo.toml --check

# Clippy over every target, warnings as errors, lucena with its feature `strategy`; lucena also alone without it, and edwards without its feature `line-hash`, which the workspace turns on, then with its feature `neon`, whose code is compiled on AArch64 alone.
clippy:
    cargo clippy --workspace --all-targets --features lucena/strategy -- -D warnings
    cargo clippy --package lucena --all-targets -- -D warnings
    cargo clippy --package lucena-edwards --all-targets -- -D warnings
    cargo clippy --package lucena-edwards --all-targets --features neon -- -D warnings

# The tests, then the doc tests, lucena with its feature `strategy`; edwards also alone without its features, then with `neon`, and its doc tests with `line-hash`.
test:
    cargo test --workspace --all-targets --features lucena/strategy
    cargo test --workspace --doc --features lucena/strategy
    cargo test --package lucena-edwards --all-targets
    cargo test --package lucena-edwards --all-targets --features neon
    cargo test --package lucena-edwards --features line-hash --doc

# The perft and conformance suites, optimised.
perft:
    cargo test --release --package lucena-conformance

# The documentation, warnings as errors; lucena and edwards also with their features.
doc-check:
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --features lucena/strategy,lucena-edwards/line-hash --no-deps

# The licence, ban and source policy of deny.toml, for the workspace and for fuzz/.
deny:
    cargo deny check licenses bans sources
    cargo deny --manifest-path fuzz/Cargo.toml check licenses bans sources

# The RUSTSEC advisories on the dependencies, those of deny.toml's `ignore` left out. Not a gate: the answer depends on the day.
advisories:
    cargo deny check advisories

# The benchmarks (docs/performance.md).
bench *arguments:
    cargo bench --workspace --bench '*' {{arguments}}

# The comparison bench with every library built for x86-64-v3 (AVX2, BMI2), in a target directory of its own, so that the default build and criterion's baselines stay as they are. Information, not the measure (docs/performance.md); it wants an x86-64 machine that has these instructions.
bench-v3 *arguments:
    @{{ if arch() == "x86_64" { "true" } else { error("bench-v3 wants an x86-64 machine; this one is " + arch()) } }}
    CARGO_TARGET_DIR="{{justfile_directory()}}/target/x86-64-v3" RUSTFLAGS="${RUSTFLAGS:-} -C target-cpu=x86-64-v3" cargo bench --package lucena-conformance --bench comparison {{arguments}}

# The instructions of the hot paths against those of an earlier revision, on this machine: fails past 5 % more (docs/performance.md).
performance revision:
    cargo run --quiet --release --package xtask -- performance {{revision}}

# The magic numbers of the slider attack tables: writes crates/lucena/src/attacks/magic_numbers.rs.
magics:
    cargo run --quiet --package xtask -- magics

# Compile the fuzz targets, with the stable toolchain: a change of the API they call shows here and not at the next `just fuzz`.
fuzz-check:
    cargo check --manifest-path fuzz/Cargo.toml --locked

# Fuzzes a target of fuzz/ (reader, replay, main_line, import, fen, epd, san or uci) for the given seconds with the nightly of the fuzz dev shell; not a gate. The seeds of the target in fuzz/seeds/ start the corpus, or edwards's fixtures when it has none; a finding lands in fuzz/artifacts/<target>. The import runs without AddressSanitizer, which keeps memory for each thread that ends: it starts some for every input, and the one unsafe code of ours it reaches, edwards's scan with NEON, is run with it by the reader target.
fuzz target seconds="600":
    mkdir -p fuzz/corpus/{{target}}
    nix develop .#fuzz --command cargo fuzz run --sanitizer {{ if target == "import" { "none" } else { "address" } }} --fuzz-dir fuzz {{target}} fuzz/corpus/{{target}} {{ if path_exists("fuzz/seeds/" + target) == "true" { "fuzz/seeds/" + target } else { "crates/edwards/tests/fixtures" } }} -- -max_total_time={{seconds}} -timeout=10

# The deterministic audit (docs/audit.md): writes audit/<date>-audit.md and .json.
audit *arguments:
    cargo run --quiet --release --package xtask -- audit {{arguments}}

# A dry run of publishing the three library crates: each packaged, and built from its package. Not a gate; it wants a clean tree (docs/releasing.md).
publish-check:
    cargo publish --workspace --dry-run

# The rule checks alone, on the given files or on every file.
rules *files:
    cargo run --quiet --package xtask -- audit --rules-only {{ if files == "" { "" } else { "--files " + files } }}
