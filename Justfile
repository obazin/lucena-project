# judith's commands. Run them inside the dev shell (direnv or nix develop).

# List the recipes.
default:
    @just --list

# Every gate of .claude/rules/quality-gates.md.
check: fmt-check clippy test doc-check deny

# Format every member.
fmt:
    cargo fmt --all

# Check the formatting without changing a file.
fmt-check:
    cargo fmt --all --check

# Clippy over every target, warnings as errors.
clippy:
    cargo clippy --workspace --all-targets -- -D warnings

# The tests, then the doc tests.
test:
    cargo test --workspace --all-targets
    cargo test --workspace --doc

# The perft and conformance suites, optimised.
perft:
    cargo test --release --package judith-conformance

# The documentation, warnings as errors.
doc-check:
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps

# The licence, ban and source policy of deny.toml.
deny:
    cargo deny check licenses bans sources

# The benchmarks (docs/performance.md).
bench *arguments:
    cargo bench --workspace --bench '*' {{arguments}}

# The magic numbers of the slider attack tables: writes crates/judith/src/attacks/magic_numbers.rs.
magics:
    cargo run --quiet --package xtask -- magics

# The deterministic audit (docs/audit.md): writes audit/<date>-audit.md and .json.
audit *arguments:
    cargo run --quiet --release --package xtask -- audit {{arguments}}

# The rule checks alone, on the given files or on every file.
rules *files:
    cargo run --quiet --package xtask -- audit --rules-only {{ if files == "" { "" } else { "--files " + files } }}
