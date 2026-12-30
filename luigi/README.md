# luigi

Tools around PGN files, in Rust, built on `edwards`, the PGN reader. A program that imports PGN files writes the same things around a reader: opening a file whatever its encoding, cutting megabytes into games, spreading the work across threads, and collecting what it stores of each game. This crate holds them. MIT-licensed, not published yet.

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

- **`PgnFile`**: a PGN file opened as UTF-8, whatever its encoding (a byte-order mark, UTF-8, UTF-16, then the legacy encodings). `open` reads it into memory; `open_mapped`, `unsafe` since the file must not change meanwhile, maps it. The only I/O in the crate.
- **`slicer`**: one `&[u8]` per game, cut where `edwards::Reader` finds the games: a tag quoted in a comment starts none, and a game needs no tag.
- **`dispatcher`**: the games of one `&[u8]` handed to worker threads, in chunks of whole games.
- **`extract_tags_in_game` and `extract_tags_in_games`**: the raw tag pairs of each game.
- **`moves_text`**: the movetext of a game's slice.
- **`simplified_game_batches` and `import_simplified_games_from_pgn`**: one batch of games per chunk, each with its tags and raw movetext, and how many games were skipped.

All of them see the same games, whatever the size of the chunks or the number of threads. On a damaged line, a slice read alone may read otherwise than in its text, which `extract_tags_in_games` and the batches read. The crate stores nothing. A program that wants another shape of concurrency composes the slicer and the extractors itself.

## Licence

MIT, see `LICENSE`.
