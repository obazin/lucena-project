# Roadmap

The milestones from an empty workspace to lucena's first release. Each becomes a GitHub issue, or an epic of issues, through `/prepare-issue` when its turn comes.

1. **Bootstrap**: the workspace, the dev shell, the gates, the audit and the agent harness. Done.
2. **Core types and the board**: squares, files, ranks, colours, roles, pieces, bitboards, attack tables (magic bitboards computed by `const fn`), the board, positions validated from a setup, FEN and EPD parsing and writing. Done.
3. **Legal moves and play**: legal-only generation with check and pin masks into a list of destination sets, `play` and `play_unchecked`, the outcome of a game; whether a pawn can capture en passant without leaving its king in check; perft to depth 6 on the published positions; a differential test against shakmaty; benchmarks against shakmaty and chess, lucena faster than both on every build. Done.
4. **Notation**: UCI and SAN parsing and writing, with check and mate suffixes; differential tests of SAN and FEN against shakmaty. Done.
5. **Zobrist hashing**: the PolyGlot key table, checked against the published hashes of its reference positions, with an en passant square counted only when a capture is legal; frozen once released (`.claude/rules/frozen-values.md`); the hash kept in the position and updated by play, checked against shakmaty's along the random games, faster than shakmaty's. Done.
6. **PGN reading**: `edwards`, a streaming tokenizer and visitor (tags, moves as SAN, NAGs, comments, variations that the visitor may skip, results), and a replayer of a game's main line; differential tests against pgn-reader on real PGN; fuzzing of the tokenizer and the replayer; a throughput benchmark, faster than pgn-reader. Done.
7. **First release**: version 0.1.0 of `lucena`, `edwards` and `luigi`, the API reviewed against `lucena/docs/scope.md`, FEN, EPD, SAN and UCI fuzzed, `lucena/CHANGELOG.md` complete, the audit at its target. Done.

## After the first release

- Repetition: threefold and fivefold repetition over a game's hashes (FIDE Articles 9.2 and 9.6.1).
- PolyGlot books: reading the moves of a position from a book, keyed by its hash.
