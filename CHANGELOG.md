# Changelog

Every change visible to a user of the published crates, newest first. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow semantic versioning, a breaking change bumping the minor version while judith is below 1.0.

## Unreleased

- The workspace: `judith`, `judith-pgn` and `judith-conformance`, empty, on edition 2024, MIT-licensed.
- `Color`, the two sides, and `Role`, the six kinds of piece.
- `Piece`, a role of a colour, read from and written as its FEN letter.
- `File` and `Rank`, with their indices and their letters and digits.
- `Square`, from a1 to h8, with its named constants, its offsets, and its name read and written (`ParseSquareError` says whether the length, the file or the rank is wrong).
