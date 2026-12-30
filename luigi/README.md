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
        for (name, value) in &game.tags {
            println!("{} = {}", String::from_utf8_lossy(name), String::from_utf8_lossy(value));
        }
    }
    Ok(())
}
```

The same file imported in batches, on several threads, each game as its tags and its raw movetext:

```rust,no_run
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut games = 0;
    for batch in luigi::import_simplified_games_from_pgn("games.pgn", None, None)? {
        // One batch per chunk of the file: a natural unit for a transaction.
        games += batch.len();
    }
    println!("{games} games");
    Ok(())
}
```

## What it provides

- **`PgnFile`**: a PGN file opened as UTF-8, whatever its encoding (a byte-order mark, then UTF-8, then the legacy encodings), mapped into memory when it is UTF-8 already. The only I/O in the crate, and its only `unsafe` block.
- **`slicer`**: one `&[u8]` per game, cut at the `[Event ` markers.
- **`dispatcher`**: the chunks of one `&[u8]` handed to worker threads.
- **`extract_tags_in_game` and `extract_tags_in_games`**: the raw tag pairs of each game.
- **`moves_text`**: the movetext of a game's slice.
- **`iter_simplified_game_batches` and `import_simplified_games_from_pgn`**: one batch of games per chunk, each with its tags and raw movetext.

Outputs are plain structs: the crate stores nothing. A program that wants another shape of concurrency composes the slicer and the extractors itself.

## Licence

MIT, see `LICENSE`.
