# Documentation

## Mandatory

- A doc comment, a module header or a page of a `docs/` directory answers three questions: what it is, why it exists, how it is used. It describes the present, concisely.
- Every public item has a doc comment; each entry point (parsing a FEN, generating moves, reading a PGN) has an example that runs as a doc test.
- Each library crate has a `README.md` in its folder: what the crate is, an example, what it provides, what it is responsible for and leaves to others, its architecture and its choices with their decisions, where its documents are. Its examples run as doc tests (`ReadmeExamples` in the crate's root module), and the audit checks the file is there. The root `README.md` presents the project to someone who does not know it: what the crates bring, how fast they are and how they compare, with the figures of `docs/performance.md`, why they are MIT-licensed, how they are kept right, and how to work on them.
- `docs/design.md` describes the architecture as it is; `docs/scope.md` what lucena provides; `CHANGELOG.md`, under `Unreleased`, every change of the published crates' behaviour or API.
- A decision goes to `docs/decisions/`, one numbered file each, never rewritten once accepted: a later decision supersedes it and says so. Its history goes to commit messages.
- Markdown paragraphs are one line each; newlines only where they mean something (headings, lists, tables, code blocks).
- A path named in a doc exists (`just audit` checks).

## Forbidden

- Narrating the past in living docs: "used to be", "was renamed from", "we considered X".
- Summarising code in `CLAUDE.md` or in a rule file.
- Hard-wrapping Markdown at a column.
