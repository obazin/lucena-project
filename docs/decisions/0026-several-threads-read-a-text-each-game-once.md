# 0026: Several threads read a text, each game once

Date: 2027-01-01. Status: accepted. Supersedes one point of decision 0018: one pass of the reader is no longer the only way to find the games. The slicer, the dispatcher and the import keep it.

## Context

Where a game starts depends on all the text before it, so decision 0018 finds the games in one pass, on one thread, and the other threads read them a second time. The pass bounds what more threads bring: on a file of gigabytes, a program that reads its games with a visitor of its own waits for it longer than for its own work.

A reader keeps little from one game to the next: its place, and a reading of the line it is on. Two readers between the same two games therefore read the same from there on, wherever each of them started.

## Decision

- `luigi::parallel_reader::read_chunks` cuts a text into chunks by guessing: from a line that opens a tag in its first column, the reader reads one game, and the next one starts the chunk. Several threads read the chunks, each game once.
- A guess is checked. A chunk is kept when the reader of the chunk before stops exactly where it starts; otherwise what was made of it is dropped, a panic included, and the reader of the chunk before goes on and reads it again. The games, and every call to the visitor, are those of one reader reading the text from its start to its end.
- A guess is made only at a line where the reader ends a comment or a value left open. No chunk then reads far past its end, and the cost stays in proportion to the text, whatever it holds.
- The program gives a function that reads the games of a chunk (`ChunkGames`) with its own visitor and returns what it makes of them; the results come back in the order of the text. `ChunkGames::read_game_again` and `ChunkGames::movetext` let a visitor skip the moves of a game on the faith of its tags and come back to them.

## Consequences

- A program that reads the games itself is no longer bounded by a pass on one thread. `crates/luigi/tests/parallel_reading.rs` and the fuzz target `import` compare the calls with those of one reader.
- A text without a tag in the first column of a line, such as games without tags, is one chunk, read by one thread.
- A text that misleads every guess, such as tags without movetexts, takes up to the time of two readings.
- The function may be called for a chunk that is dropped, so it gives its work back instead of writing it elsewhere.
- What the reader takes for a game and that has neither tag nor move is given too, where the slicer joins it to the game before.
