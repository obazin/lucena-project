# Changelog

Every change visible to a user of the published crates, newest first. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow semantic versioning, a breaking change bumping the minor version while judith is below 1.0.

## Unreleased

- The set operators of bitboards: `&`, `|`, `^`, `-` and `!`, with their assigning forms.
- Iterating a bitboard's squares in ascending order (`Squares`), and collecting squares into a bitboard.
- `Bitboard`, a set of squares: the constants `EMPTY`, `FULL`, `WHITE_HALF` and `BLACK_HALF`; the sets `from_file` and `from_rank`, and one square's set through `From<Square>`; and `contains`, `insert`, `remove`, `with`, `without`, `count`, `is_empty` and `first`.
- `Square`, from a1 to h8, with its named constants, its offsets, and its name read and written (`ParseSquareError` says whether the length, the file or the rank is wrong).
- `File` and `Rank`, with their indices and their letters and digits.
- `Piece`, a role of a colour, read from and written as its FEN letter.
- `Color`, the two sides, and `Role`, the six kinds of piece.
- The workspace: `judith`, `judith-pgn` and `judith-conformance`, empty, on edition 2024, MIT-licensed.
