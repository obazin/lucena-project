# luigi

From a PGN file on a disk to games in your program: 571,200 of them in a fifth of a second, on eight threads.

Around a PGN reader, every import needs the same plumbing: open a file whatever its encoding, cut hundreds of megabytes into games, spread them over threads without losing one, and collect what is kept of each. luigi is that plumbing. Whatever the size of the chunks or the number of threads, it finds the same games.

It is built on `edwards`, the PGN reader, and MIT-licensed. The package is named `lucena-luigi`, the crate in code `luigi`.

## Example

The tags of every game of a file, read as UTF-8 whatever the file's encoding:

```rust,no_run
use luigi::{PgnFile, extract_tags_in_games};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let file = PgnFile::open("games.pgn")?;
    for game in extract_tags_in_games(file.as_bytes()) {
        let game = game?;
        for (name, value) in game.pairs() {
            println!("{} = {}", String::from_utf8_lossy(name), String::from_utf8_lossy(value));
        }
    }
    Ok(())
}
```

The same file imported in batches, on several threads, each game as its tags and its raw movetext:

```rust,no_run
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let options = luigi::dispatcher::DispatchOptions::default();
    let (mut games, mut skipped) = (0, 0);
    for batch in luigi::import_simplified_games_from_pgn("games.pgn", options)? {
        // One batch per chunk of the file: a natural unit for a transaction.
        games += batch.games().len();
        skipped += batch.skipped();
    }
    println!("{games} games, {skipped} skipped for a comment left open");
    Ok(())
}
```

## What it provides

- **`PgnFile`**: a PGN file opened as UTF-8, whatever its encoding (a byte-order mark, UTF-8, UTF-16, then the legacy encodings). `open` reads it into memory, a large one with several threads; `open_mapped`, `unsafe` since the file must not change meanwhile, maps it. The only I/O in the crate.
- **`slicer`**: one `&[u8]` per game, cut where `edwards::Reader` finds the games: a tag quoted in a comment starts none, and a game needs no tag.
- **`dispatcher`**: the games of one `&[u8]` handed to worker threads, in chunks of whole games.
- **`parallel_reader`**: the games of one `&[u8]` read by several threads with your own `edwards::Visitor`, each game once, the results in the order of the text. The fastest way through a large file for a program that reads the games itself.
- **`extract_tags_in_game` and `extract_tags_in_games`**: the raw tag pairs of each game.
- **`moves_text`**: the movetext of a game's slice.
- **`simplified_game_batches` and `import_simplified_games_from_pgn`**: one batch of games per chunk, each with its tags and raw movetext, and how many games were skipped.

All of them see the same games, whatever the size of the chunks or the number of threads. On a damaged line, a slice read alone may read otherwise than in its text, which `extract_tags_in_games` and the batches read. The crate stores nothing. A program that wants another shape of concurrency composes the slicer and the extractors itself.

## How fast it is

A 408 MiB file, 571,200 games as tags and movetext, on an Apple M5 Pro, the file already in the system's cache:

| Threads | Time | Throughput |
|---|---|---|
| 1 | 0.775 s | 526 MiB/s |
| 4 | 0.295 s | 1,382 MiB/s |
| 8 | 0.212 s | 1,924 MiB/s |

Eight threads are not eight times faster: a single pass finds where the games start, in about 0.16 s, and no number of threads goes below it. `parallel_reader` has no such pass: a visitor that counts the moves of the same games takes 0.482 s with one reader, 0.067 s on eight threads and 0.047 s on twelve.

## What it is responsible for

luigi stands between a file and the reader: it opens the file, decodes it, finds the games, and spreads the work. It is the only crate of the workspace that touches files or threads, or that copies what it reads.

It leaves the meaning of a PGN text to `edwards`, and stores nothing: a database, its schema and its transactions are the program's.

## Architecture

```text
file ─▶ PgnFile ─▶ slicer ─▶ dispatcher ─▶ tags and movetext of each game ─▶ batches
        UTF-8     one pass    chunks of whole games, one per free thread
```

- **One pass of the reader finds where the games start**, their moves skipped. It is several times faster than reading the games on one thread.
- **The threads take whole games**, in chunks, and read each with the reader as the pass left it. What they find does not depend on the size of the chunks or the number of threads.
- **`parallel_reader` needs no pass**: each thread starts at a guessed game, and the guess is kept only when the reader of the chunk before stops there. The games are those of one reader.
- **Batches wait in a short queue**, so a slow program holds the import back and memory stays bounded.

## Choices

| Choice | Why |
|---|---|
| A crate of its own, not a feature of `edwards` | Files, threads and allocation are what the reader does without ([0016](../../docs/decisions/0016-luigi-holds-the-tools-around-pgn-files.md)) |
| Games are cut where the reader finds them, never at the text `[Event ` | A tag quoted in a comment is no game, and a game may have no `Event` tag ([0018](../../docs/decisions/0018-luigi-cuts-games-where-the-reader-does.md)) |
| Reading into memory is the default, mapping is `unsafe` | A mapped file that changes breaks Rust's rules, and only the caller can promise that it does not ([0018](../../docs/decisions/0018-luigi-cuts-games-where-the-reader-does.md)) |
| Raw tags and movetext, not a game model | What a program keeps of a game is its own choice |
| Damaged games are counted, not hidden | An import can say what it left out |

[The design](../../docs/design.md) places it beside the other crates, [the performance page](../../docs/performance.md) has the figures of the import, and [the changelog](../../CHANGELOG.md) the changes of each version.

## Licence

MIT, see `LICENSE`.
