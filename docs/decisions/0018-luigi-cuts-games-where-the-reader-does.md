# 0018: luigi cuts games where the reader does

Date: 2026-12-30. Status: accepted. Supersedes decision 0016 on how a file is read and on `bstr`.

## Context

`luigi` gives the games of a PGN file: one slice each, their tags, or batches of them read by several threads. A boundary found by searching the bytes for `[Event ` or a blank line is not the reader's: a tag quoted in a comment starts a game, a game without an `Event` tag joins the one before it, and a file cut into chunks before its games are known gives games that depend on the size of a chunk. A file mapped into memory is given as a `&[u8]`, which must not change, and no program can promise that for a file it does not control.

## Decision

- One pass of `edwards::Reader` over the whole text finds the games, their movetexts skipped, through `Reader::offset`. A chunk is a group of whole games, handed to the next thread that is free; a game longer than a chunk is a chunk of its own, and a chunk holds 16,384 games at most, since a game of a few bytes takes more memory to hand over than its text. `Reader::movetext_offset` tells where a game's movetext starts.
- A game has a tag, broken or not, or a move; it needs no `Event` tag. What the reader takes for a game and that has neither, such as a result written twice, stays at the end of the game before it.
- A thread reads a game with the reader as the pass left it before that game: the tags and the movetext are those of one reader reading the text from its start to its end.
- A game with a comment left open after its first tag is refused alone, since its moves or its end are in doubt, and a batch counts those it leaves out. A comment left open before the first tag the reader finds ends there, and the game is given from that tag on. A panic of the import's threads is raised again in the program that takes the batches; dropping the batches early stops the threads and waits for them, so that nothing uses the text afterwards.
- `PgnFile::open` and the import read the file into memory. Mapping it is `PgnFile::open_mapped`, an `unsafe` function whose condition, a file nothing changes meanwhile, is the caller's.
- An encoding is guessed, and a guess may be wrong. A character of two bytes may end with the byte of a bracket or a brace, so where a wrong guess may have taken the one that closes a tag or a comment, and Windows-1252 leaves fewer unpaired, a tag line and the lines up to the next one are read as Windows-1252: their names are garbled, their moves kept.
- The reader ends a line at a line feed (decision 0010). `PgnFile` makes a line feed of each carriage return that none follows; a text given as bytes is read as it is.

## Consequences

- The games, their tags and their movetexts are the same for any chunk size and any number of threads: `crates/luigi/tests/boundaries.rs` and the fuzz target `import` compare them with the reader's.
- The pass runs on one thread, so it bounds what more threads bring; it reads several times faster than one thread reads tags and copies movetexts.
- A UTF-8 file takes its size in memory, and one in another encoding several times its size while it is decoded. A program that cannot afford it, and controls the file, maps it.
- A slice read alone may read otherwise than in its text where a line is damaged, and a `%` that follows the last tag on its line, which is a word in the text, escapes the line at the start of a movetext. A program that needs the exact moves of a damaged file reads the file with `edwards::Reader`.
- `luigi` depends on `lucena`, `chardetng`, `encoding_rs`, `memmap2` and `thiserror` beside `edwards`.
