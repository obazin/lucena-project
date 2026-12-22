# Design

## What judith is

A Rust library of the rules of standard chess and of its notations, MIT-licensed so that any program can depend on it (`docs/scope.md`, `docs/decisions/0001-scope-and-licence.md`). It covers standard chess only: no variant and no Chess960, now or later, which keeps castling and FEN to their standard forms. It knows nothing of the programs that use it.

## Crates

- `judith`: the core, with no dependency. Squares, files, ranks, colours, roles and pieces; bitboards; the board; positions with their legal moves; FEN and EPD; SAN; UCI; Zobrist hashes.
- `judith-pgn`: the PGN reader, on top of `judith` for SAN.
- `judith-conformance`: never published. Perft, the differential tests against shakmaty and pgn-reader, and the comparison benchmarks. The only member allowed to depend on those GPL-licensed crates (`.claude/rules/clean-room.md`).
- `xtask`: never published. The deterministic audit (`docs/audit.md`), and the search of the magic numbers of the slider attack tables (`just magics`).

## Representation

The ideas come from jordanbray/chess (MIT, `NOTICE.md`), which is faster than shakmaty:

- `Square` is a `u8` from 0 (a1) to 63 (h8), `Bitboard` a `u64` with bit `n` for square `n`; both are `Copy` newtypes.
- Slider attacks come from fancy magic bitboards. `just magics` (`xtask/src/magic_numbers.rs`) searches the magic numbers from a fixed seed and writes them to `crates/judith/src/attacks/magic_numbers.rs`, which is committed, so the numbers are reproducible and the build needs no search. The tables are filled at compile time by `const fn`, the rook's in parts of 10,240 entries so that each evaluation stays under the compiler's step limit: no build script and no initialisation at runtime. All attack tables are internal to the crate.
- The board holds the pieces as bitboards: the occupied squares, White's squares (Black's are the rest of the occupied ones) and the squares of each role, so the occupied squares are read without a union and a piece moved changes fixed sets; it and the position built on it are small and `Copy`: playing a move copies the position, there is no undo. Beside the board, the position caches the checkers and the pinned pieces of the side to move, found together each time a position is built: knights and pawns by the squares they attack the king from, and the opposing rooks, bishops and queens on the king's lines, read from two tables of the rays from each square on an empty board, each a checker with nothing between it and the king, a pinner with one piece of the king's side between (`crates/judith/src/position.rs`). So legality is settled while generating, with check and pin masks, instead of playing each move and testing it. Under a single check a piece other than the king may only capture the checker or step between; a pinned piece keeps to the line of its pin; the king is tested on the board without it, so it cannot step away along a checking line. En passant, the one move that removes a piece off its destination square, is judged on the board after it (`crates/judith/src/generation.rs`).
- Move generation fills a fixed-capacity list on the stack, never the heap: one entry per piece that can move, its origin, its role and the bitboard of its legal destinations; the unpinned pawns share one entry per step (an advance of one or two squares, a capture on each side), their destinations found by shifting the set of pawns; at most 23 entries with the pinned pawns and the en passant captures (`docs/decisions/0007-the-move-list-holds-destination-sets.md`). The number of moves is a sum of popcounts, so counting them builds none; each `Move` is built when the list is iterated, its captured role read from the board the list keeps.
- The Zobrist hash uses the PolyGlot key table, the public standard of opening books, so its values can be checked against published ones (`docs/decisions/0009-the-zobrist-hash-is-polyglot-s-with-a-legal-en-passant.md`). The position keeps the hash of its board, castling rights and side to move, 8 bytes that bring it to 104: computed from scratch when a position is built from a setup, then updated by `play_unchecked` from the move, the key of each piece taken off or put on its square, the castling rook's two, White to move's, and one key for the castling rights the move ends, read from a table of the 16 sets of rights. `Position::zobrist` reads it and adds the en passant file's key only when the capture is legal, so it costs a read after any move but a two-square advance. The keys are rearranged at compile time by colour, role and square, so a lookup needs no bound check (`crates/judith/src/zobrist.rs`). Rust's `Hash` for a position feeds its setup, not the kept hash: the Zobrist keys are public, so positions can be built to share a hash, and only a hasher keyed over the whole board keeps such positions apart in a map; a program that trusts its input keys a map by `Position::zobrist` instead. Tests compare the kept hash with the one computed from scratch after every move of the reference positions and along random games, and the PolyGlot games with their published hashes.

## Interface

- Named in full words (`.claude/rules/api.md`), with the chess standards kept as names (`Fen`, `San`, `Uci`, `Pgn`): `en_passant_square`, `fullmove_number`, never an abbreviation.
- Parsing never panics: FEN, EPD, SAN, UCI and PGN input returns a typed error.
- `play_unchecked` exists for replaying moves already known legal (a PGN main line after SAN conversion); `play` checks, through `is_legal`. Judging one move generates only the moves of the piece on its origin, under the same check and pin masks as the full generation, and finds the move among them: no other piece's moves are generated.
- `outcome` decides only what the position alone decides: checkmate, stalemate, insufficient material and the seventy-five-move rule, in that order (`docs/decisions/0006-the-outcome-is-decided-from-the-position-alone.md`); repetition needs the game's history, which the caller holds.
- Notation is read from bytes: `Uci` and `San` parse a `&str` or a `&[u8]` without allocating, and write themselves through `Display` with no `String`. A UCI move converts to a legal move from the moves of its origin alone. A SAN is read to the letter of the PGN standard or leniently (`docs/decisions/0008-san-is-read-strictly-or-leniently.md`); it converts without listing the position's moves: a knight's, bishop's, rook's or queen's origins come from the lines and jumps that reach the destination under the check and pin masks, a pawn's from its destination and the file written. The SAN writer disambiguates against those same origins and always writes the check or mate suffix.

## Conformance

judith is right when independent references agree with it:

1. Perft node counts of published test positions: the Chess Programming Wiki's to depth 6 and Martin Sedlak's suite of move generation pitfalls, read from EPD fixtures in `crates/judith-conformance/tests/fixtures/`, every count in release mode (`just perft`) and those up to 2,000,000 nodes in debug mode.
2. Differential tests against shakmaty (`crates/judith-conformance/tests/shakmaty.rs`): 10,000 random games in release mode, each move played by both libraries, with the same FEN after every move (shakmaty's written with every en passant square kept, as the PGN standard has it, `docs/decisions/0002-fen-and-epd-follow-the-pgn-standard.md`), each library reading the other's to the same position, and the same legal moves, checking pieces, checkmate, stalemate, insufficient material and legal en passant square at every position; for every legal move, the same SAN with its suffix and the same UCI, each read back by judith to the same move.
3. For the Zobrist hash, the published PolyGlot hashes of reference positions.

## Performance

Measured, never assumed (`.claude/rules/performance.md`, `docs/performance.md`): perft speed, PGN replay throughput and SAN conversion, each against shakmaty and chess on the same machine.
