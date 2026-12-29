# Fixtures

The perft fixtures hold published positions with their node counts, each file citing its source in its first lines.

`sample.pgn` is a corpus of 14,280 games of FIDE events, master games in standard SAN: each game its tags and its moves, with two comments and no variation, NAG or annotation glyph in any movetext. Game records, the moves played and the facts of each game, are public domain; the file is used for testing only. The PGN conformance tests read it whole in release builds (`just perft`) and in part in debug builds: lucena's PGN events are compared with pgn-reader's, game by game, and every position lucena's replayer reaches with shakmaty's.

`annotated.pgn` is a game written for these tests, its moves with NAGs, glyphs, a comment and a variation between them, replayed by lucena and by shakmaty along with lucena-pgn's fixtures with no fault.
