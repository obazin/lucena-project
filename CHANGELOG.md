# Changelog

Every change visible to a user of the published crates, newest first. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow semantic versioning, a breaking change bumping the minor version while judith is below 1.0.

## Unreleased

- `judith-pgn`: `Visitor::san`, called for each move with judith's `San`, read leniently past its move number (decision 0008), and the bytes it was read from; `Visitor::nag` and `Nag`, for each NAG, the annotation glyphs `!`, `?`, `!!`, `??`, `!?` and `?!` given as NAGs 1 to 6 after their move; `e.p.` dropped; `PgnErrorKind::InvalidSan`, for a word that is no SAN with judith's `SanSyntaxError` as its source, and `PgnErrorKind::InvalidNag`, for a NAG above 255 or without digits.
- `judith-pgn`: `Reader`, which reads PGN games one after the other from a byte slice in place, without allocating, a byte-order mark skipped and the lines a `%` escapes left out; `Visitor`, called for each game's tags (name and raw value), the start of its movetext, its comments (raw), its variations and their ends, its result and its end; `Control`, with which the visitor skips the movetext, a variation or the rest of a game, or stops it; `GameResult`; and `PgnError` with `PgnErrorKind`, the faults given to the visitor with their offset: a malformed tag, an unterminated tag value or comment, a closing parenthesis with no variation open, a variation left open at the end of a game, and a result inside a variation (decision 0010).
- `Position::zobrist`: the position's Zobrist hash on the PolyGlot key table, its pieces, castling rights and side to move, and the en passant file only when the capture is legal; the clocks are not hashed (decision 0009). Its definition is frozen from the first release. The position keeps the hash, computed when it is built and updated by `play` and `play_unchecked`, so reading it costs a read and, after a two-square advance, a legality check of the en passant capture; a position is 104 bytes.
- Rust's `Hash` for `Position` feeds its setup alone, leaving out the checkers, the pinned pieces and the kept Zobrist hash, which follow from it; a program wanting a cheaper key uses `Position::zobrist`.
- `Zobrist`, a 64-bit hash of a position on the PolyGlot key table (decision 0009): `value` and `From<Zobrist> for u64` give its number, `to_be_bytes` its 8 bytes in big-endian order, `From<u64>` and `from_be_bytes` build it back from either, and `{:x}` writes it as 16 hexadecimal digits.
- `San::to_move`, `San::to_move_lenient` and `SanError`: a SAN converted to the one legal move it names, or `Illegal` when none matches and `Ambiguous` when several do; the strict conversion checks the `x`, the lenient one does not, and neither checks the suffix (decision 0008).
- `San::from_move`: a legal move written as SAN in the PGN standard's export form, its origin written as far as needed to tell it from the other pieces of its role that may legally go to the same square, with `+` or `#` when it checks or mates.
- `San::parse_lenient` and `San::parse_bytes_lenient`, which also read castling with zeros, a promotion without `=` or in lowercase, and a pawn's capture without `x`, written back in the standard's form.
- `San`, `Suffix` and `SanSyntaxError`: `San::parse`, `San::parse_bytes` and `FromStr` read a SAN to the letter of the PGN standard, section 8.2.3, held without a position with its role, the origin written, the capture, the destination, the promotion or the castling side, and its `+` or `#`; `Display` writes it back in the standard's form.
- `Uci::to_move` and `IllegalUciError`: a UCI move converted to the legal move of a position with its origin, destination and promotion, generating only the moves of the piece on its origin.
- `Uci` and `UciSyntaxError`: `Uci::parse`, `Uci::parse_bytes` and `FromStr` read a move as the UCI protocol writes it, its squares then a lowercase promotion letter, castling as the king's two-square move, the null move `0000` refused; `Display` writes it back, and `Uci::from_move` writes a `Move`.
- `Position::outcome` and `Outcome`: checkmate with its winner, stalemate, insufficient material and the seventy-five-move rule, decided from the position alone (decision 0006); `Position::is_checkmate`, `Position::is_stalemate`, `Position::is_insufficient_material` and `Position::can_claim_fifty_move_draw`.
- `Position::legal_en_passant_square`: the en passant square only when a pawn of the side to move can take there legally, unlike `Position::en_passant_square`, which gives it after every two-square advance.
- `Position::play`, which plays a legal move and returns the next position or an `IllegalMoveError`, and `Position::play_unchecked`, for moves already known legal: castling rights end when a king or rook leaves its square or a rook is taken there, the en passant square is set after every two-square advance, and the clocks stop at their largest values.
- `Position::legal_moves` and `Position::is_legal`: the legal moves of the side to move by the FIDE Laws, castling and en passant included, generated with check and pin masks into a `MoveList`.
- `Position::checkers` and `Position::is_check`: the pieces giving check to the side to move, kept with the position when it is built.
- `MoveList`, a position's legal moves on the stack as each piece's set of destinations (decision 0007): `len` counts them by popcount, `iter` (a `Moves` iterator), `get` and `contains` build each `Move` by value.
- `Move`, a move as a position gives it: origin, destination, role, captured role, promotion, castling side and en passant, in four bytes; castling is the king's move of two squares.
- `Setup::epd` and `Position::epd`, which write the four fields of an EPD record.
- `Epd::parse_lenient`, which also accepts loose spaces and tabs between the fields, the operations and the operands.
- `Epd`, `Operation` and `EpdSyntaxError`: `Epd::parse` reads an EPD record to the letter of the PGN standard, section 16.2, its operations kept as read and its clocks taken from `hmvc` and `fmvn`; `Epd` writes itself back unchanged.
- `Position::from_fen`, `Position::from_fen_lenient` and `Position::fen`, and `FenError`, which says whether the text or the position is wrong.
- `Position::from_setup_lenient`, which drops the castling rights and the en passant square the board contradicts before checking the rest.
- `Position`, a setup checked once when built: one king a side, no pawn on a back rank, at most 16 pieces and 8 pawns a side and no more promoted pieces than missing pawns, castling rights and an en passant square the board agrees with, the side not to move not in check, at most two checkers; `PositionError` names the first check that failed.
- `Setup::from_fen_lenient`, which also accepts loose spaces and tabs, a missing halfmove clock or fullmove number, and a fullmove number of 0.
- `Setup::from_fen`, reading a FEN to the letter of the PGN standard, section 16.1, and `FenSyntaxError`, which names the first wrong field.
- `Setup::fen`, a setup written as FEN, the en passant square written whenever the setup holds one.
- `Setup`, the six fields of a position not yet validated, with `starting` and a getter and a setter for each field; `set_en_passant_square` refuses a square off ranks 3 and 6, so every setup writes a FEN its reader accepts.
- `CastlingRights`, the four rights of castling, with `NONE`, `ALL`, `has`, `insert` and `remove`, and `CastlingSide`, the king's or the queen's.
- `Material`, how many pieces of each role each side has, from `Board::material`, read with `count`.
- `Board`, the pieces on the 64 squares: `empty` and `starting`; `piece_at`, `by_color`, `by_role`, `by_piece` and `occupied`; and `set_piece` and `remove_piece`, which accept any arrangement.
- The set operators of bitboards: `&`, `|`, `^`, `-` and `!`, with their assigning forms.
- Iterating a bitboard's squares in ascending order (`Squares`), and collecting squares into a bitboard.
- `Bitboard`, a set of squares: the constants `EMPTY`, `FULL`, `WHITE_HALF` and `BLACK_HALF`; the sets `from_file` and `from_rank`, and one square's set through `From<Square>`; and `contains`, `insert`, `remove`, `with`, `without`, `count`, `is_empty` and `first`.
- `Square`, from a1 to h8, with its named constants, its offsets, and its name read and written (`ParseSquareError` says whether the length, the file or the rank is wrong).
- `File` and `Rank`, with their indices and their letters and digits.
- `Piece`, a role of a colour, read from and written as its FEN letter.
- `Color`, the two sides, and `Role`, the six kinds of piece.
- The workspace: `judith`, `judith-pgn` and `judith-conformance`, empty, on edition 2024, MIT-licensed.
