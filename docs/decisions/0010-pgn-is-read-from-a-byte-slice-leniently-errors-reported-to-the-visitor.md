# 0010: PGN is read from a byte slice, leniently, errors reported to the visitor

Date: 2026-12-22. Status: accepted.

## Context

A PGN file holds games one after the other: a tag section of `[Name "value"]` pairs, then the movetext, moves in SAN with move numbers, annotation glyphs and NAGs, brace and semicolon comments, variations in parentheses that may nest, and a result (PGN standard, sections 5, 6, 8.1 and 8.2). Files found in the wild are large, often far from the standard's export format, and sometimes broken: a missing result, an unterminated comment, a tag with no closing bracket, castling with zeros. A program reading them wants every game it can read, at the speed of the disk, and to hear about the faults without the reading stopping. Most programs want a few things of each game, its tags or its main line, and nothing of the rest.

Reading through `std::io::Read` needs a buffer, a limit on the length of a token that must fit in it, and a copy of every token that straddles two reads. Building a tree of each game allocates for every node and recurses into variations, which a deep enough nesting turns into a stack overflow.

## Decision

- The input is a byte slice, read in place. `Reader::new(&[u8])` takes the whole input; tags, comments and move tokens are handed out as slices of it, never copied, so a visitor may keep them as long as the input lives. A file larger than memory is memory-mapped by the caller, a stream read fully first. A byte-order mark at the start is skipped; bytes are never checked as UTF-8.
- Nothing is allocated, and judith-pgn depends on judith alone. Variations are tracked by a depth counter, never by recursion or a stack, so no input exhausts memory or the stack.
- The reader calls a visitor, a trait whose methods all have defaults but `end_game`, which gives the game's output. Each method returns a `Control`: `Continue`; `Skip`, which from `begin_movetext` skips the movetext, from `begin_variation` the variation and from `error` the rest of the game, and elsewhere means `Continue`; `Stop`, which ends the game at once. Skipped text is still tokenised, to find where it ends, but reported to no one.
- Tags and comments are raw: a tag is its name and the bytes between its quotes, escapes left as written; a comment the bytes between its braces, or after its semicolon to the end of the line. A line starting with `%` is skipped (section 6).
- Reading is lenient. A game ends at its result, at a tag pair after its movetext (a `[`, a name and a quote) or a tag of the Seven Tag Roster (section 8.1.1) it holds already, its result missing then, or at the end of the input, and `end_game` is called for every game begun. Comments followed by a tag are the tag section's, of the game that tag belongs to, and closed comments followed by nothing belong to no game, so a file's heading or a note after a result starts no game of its own. In a movetext, a comment stays with it, so that no look ahead is spent on the movetext's comments: after a game missing its result, the comments before the next game's tags are that game's. A tag value ends at a quote followed by the tag's `]`, so that quotes inside it need no escape, and runs over lines when that quote is the first on them and comes before a blank line or a line starting with `[`, which section 7 forbids; else it is left open and ends at its first line. A line opening a tag pair ends a brace comment, reported left open, even when its `}` comes later: the price of reading the games after a comment left open, since a comment holding a tag pair on a line of its own is not met in practice. Moves are read with judith's lenient SAN (decision 0008), once move numbers, annotation glyphs and `e.p.` are split off.
- A fault is a value, `PgnError`, given to the visitor's `error` with its byte offset in the input and its kind; it never panics and never ends the reading. After `Continue`, reading resumes at the next token; after `Skip`, at the next game.

## Consequences

- Reading allocates nothing per game or per token, and its speed is that of a scan of the slice.
- A visitor that keeps nothing costs nothing for what it ignores; one that wants owned text copies the slices itself, and unescapes tag values itself.
- A program reading a stream or a compressed file holds it in memory first, or maps it; reading from `std::io::Read` through a fixed buffer is a later capability, with a limit on a token's length.
- A broken game still reaches the visitor, its faults named and placed, and the games after it are read.
