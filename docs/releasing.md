# Releasing

How a release of `lucena`, `edwards` and `luigi` is made, and what it freezes. The three share one version and are released together (`docs/decisions/0020-the-crates-are-released-together-by-hand.md`). Every step runs inside the dev shell.

## The steps

On a branch from `develop`:

1. **The version**: `version` of `[workspace.package]` in `Cargo.toml`, the versions of `lucena` and `edwards` in `[workspace.dependencies]`, `version` in `flake.nix`, and the tag in the dependency lines of `README.md` and `crates/edwards/README.md`. `cargo check --workspace` and `cargo check --manifest-path fuzz/Cargo.toml` update the two lock files. Below 1.0, a breaking change bumps the minor version, anything else the patch version.
2. **The changelog**: in `CHANGELOG.md`, `## Unreleased` becomes `## <version> - <date of the tag>`, with a new empty `## Unreleased` above it. A higher `rust-version` is an entry.
3. **The checks**: `just check` and `just perft`; then, the release committed and the tree clean, `just publish-check`, which packages each crate and builds it from its package; `just audit`, its report committed, no dimension below the audit before the milestone; `just performance v<previous version>`, for the small slowdowns that add up.

Then, each with the maintainer's go:

4. **The merges**: the branch into `develop`, then `develop` into `main`, by fast-forward (`.claude/rules/git.md`), once CI is green on a pull request from `develop` into `main`: `develop` itself has no CI.
5. **The tag**: `git tag -a v<version> -m "lucena, edwards and luigi <version>"` on `main`.
6. **The push**: `git push origin develop main v<version>`. A program can depend on the crates by this tag.
7. **crates.io**: `cargo publish --workspace`, in the order `lucena`, `lucena-edwards`, `lucena-luigi`. It makes the source of the crates public, and a version published can be yanked, never replaced or deleted at will.

On crates.io the names `edwards` and `luigi` belong to other projects, so the two crates are packaged as `lucena-edwards` and `lucena-luigi` (`docs/decisions/0023-edwards-and-luigi-are-published-under-lucena-s-name.md`). A name is held only once a version is published under it, and the dry run does not say whether it is free: check it before the first publication.

## What a release freezes

- What `.claude/rules/frozen-values.md` lists: the Zobrist hash, the text of the FEN, EPD, SAN and UCI writers, the main line of a game and its hash. Programs store them.
- The public API of the version: a program on `0.1` builds with every `0.1.x`. The definitions of the strategic features may change in a minor version (`docs/decisions/0019-strategic-features-are-a-feature-of-lucena.md`).
- The tag: it is never moved. A mistake is mended by the next version.
