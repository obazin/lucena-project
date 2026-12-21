# Roadmap

The milestones from an empty workspace to judith's first release. Each becomes a GitHub issue, or an epic of issues, through `/prepare-issue` when its turn comes.

1. **Bootstrap**: the workspace, the dev shell, the gates, the audit and the agent harness. Done.
2. **Core types and the board**: squares, files, ranks, colours, roles, pieces, bitboards, attack tables (magic bitboards computed by `const fn`), the board, positions validated from a setup, FEN and EPD parsing and writing. Done.
3. **Legal moves and play**: legal-only generation with check and pin masks, `play` and `play_unchecked`, the outcome of a game; whether a pawn can capture en passant without leaving its king in check; perft to depth 6 on the published positions; the first benchmarks against shakmaty and chess; an optional BMI2 PEXT feature for slider attacks, giving the same results as the magic bitboards, with the benchmark that shows its gain.
4. **Notation**: UCI and SAN parsing and writing, with check and mate suffixes; differential tests of SAN and FEN against shakmaty.
5. **Zobrist hashing**: the PolyGlot key table, checked against the published hashes of its reference positions, with an en passant square counted only when a capture is legal; frozen once released (`.claude/rules/frozen-values.md`).
6. **PGN reading**: `judith-pgn`, a streaming tokenizer and visitor (tags, moves as SAN, NAGs, comments, variations that the visitor may skip, results); differential tests against pgn-reader on real PGN; fuzzing of the tokenizer; a throughput benchmark.
7. **First release**: version 0.1.0 of `judith` and `judith-pgn`, the API reviewed against `docs/scope.md`, `CHANGELOG.md` complete, the audit at its target.
