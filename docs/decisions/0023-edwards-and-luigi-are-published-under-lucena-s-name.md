# 0023: edwards and luigi are published under lucena's name

Date: 2026-12-30. Status: accepted.

## Context

On crates.io, `edwards` is a crate about elliptic curves and `luigi` a placeholder, each of another owner. `lucena` is free, and so are `lucena-edwards` and `lucena-luigi`. A package and the library it holds may have different names.

## Decision

- The packages are `lucena`, `lucena-edwards` and `lucena-luigi`. The libraries are `lucena`, `edwards` and `luigi`: code says `use edwards::Reader`.
- Their folders, and the documents, keep the short names. The package's name appears where cargo asks for it: a dependency line, `--package`, a feature on the command line.

## Consequences

- A program that depends on `edwards` or `luigi` by git changes its dependency line, `lucena-edwards = { git = … }`, and no line of code.
- The three are found together on crates.io.
