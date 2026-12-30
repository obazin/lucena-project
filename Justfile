# The workspace's commands. Run them inside the dev shell (direnv or nix develop).

# List the recipes.
default:
    @just --list

# Every gate of .claude/rules/quality-gates.md.
check: fmt-check clippy test fuzz-check doc-check deny

# Format every member, and the fuzz targets.
fmt:
    cargo fmt --all
    cargo fmt --manifest-path lucena/fuzz/Cargo.toml

# Check the formatting without changing a file.
fmt-check:
    cargo fmt --all --check
    cargo fmt --manifest-path lucena/fuzz/Cargo.toml --check

# Clippy over every target, warnings as errors, lucena with its feature `strategy`; lucena also alone without it, and edwards without its feature `line-hash`, which the workspace turns on.
clippy:
    cargo clippy --workspace --all-targets --features lucena/strategy -- -D warnings
    cargo clippy --package lucena --all-targets -- -D warnings
    cargo clippy --package edwards --all-targets -- -D warnings

# The tests, then the doc tests, lucena with its feature `strategy`; edwards also alone without its feature, and its doc tests with it.
test:
    cargo test --workspace --all-targets --features lucena/strategy
    cargo test --workspace --doc --features lucena/strategy
    cargo test --package edwards --all-targets
    cargo test --package edwards --features line-hash --doc

# The perft and conformance suites, optimised.
perft:
    cargo test --release --package lucena-conformance

# The documentation, warnings as errors; lucena and edwards also with their features.
doc-check:
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --features lucena/strategy,edwards/line-hash --no-deps

# The licence, ban and source policy of deny.toml, for the workspace and for lucena/fuzz/.
deny:
    cargo deny check licenses bans sources
    cargo deny --manifest-path lucena/fuzz/Cargo.toml check licenses bans sources

# The benchmarks (lucena/docs/performance.md).
bench *arguments:
    cargo bench --workspace --bench '*' {{arguments}}

# The magic numbers of the slider attack tables: writes lucena/src/attacks/magic_numbers.rs.
magics:
    cargo run --quiet --package xtask -- magics

# Compile the fuzz targets, with the stable toolchain: a change of the API they call shows here and not at the next `just fuzz`.
fuzz-check:
    cargo check --manifest-path lucena/fuzz/Cargo.toml --locked

# Fuzzes a target of lucena/fuzz/ (reader, replay, main_line, import, fen, epd, san or uci) for the given seconds with the nightly of the fuzz dev shell; not a gate. The seeds of the target in lucena/fuzz/seeds/ start the corpus, or edwards's fixtures when it has none; a finding lands in lucena/fuzz/artifacts/<target>. The import runs without AddressSanitizer, which keeps memory for each thread that ends: it starts some for every input, and calls no unsafe code of ours.
fuzz target seconds="600":
    mkdir -p lucena/fuzz/corpus/{{target}}
    nix develop .#fuzz --command cargo fuzz run --sanitizer {{ if target == "import" { "none" } else { "address" } }} --fuzz-dir lucena/fuzz {{target}} lucena/fuzz/corpus/{{target}} {{ if path_exists("lucena/fuzz/seeds/" + target) == "true" { "lucena/fuzz/seeds/" + target } else { "edwards/tests/fixtures" } }} -- -max_total_time={{seconds}} -timeout=10

# The deterministic audit (docs/audit.md): writes audit/<date>-audit.md and .json.
audit *arguments:
    cargo run --quiet --release --package xtask -- audit {{arguments}}

# A dry run of publishing the three library crates: each packaged, and built from its package. Not a gate; it wants a clean tree (lucena/docs/releasing.md).
publish-check:
    cargo publish --workspace --dry-run

# The rule checks alone, on the given files or on every file.
rules *files:
    cargo run --quiet --package xtask -- audit --rules-only {{ if files == "" { "" } else { "--files " + files } }}
