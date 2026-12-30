# edwards

A streaming PGN reader for standard chess, in Rust, built on `lucena`. It reads the games of a byte slice in place, one after the other, and calls a visitor for each tag, move, NAG, comment, variation and result. Nothing is copied and nothing is allocated. MIT-licensed.

## Example

A visitor keeps what it needs and skips the rest:

```rust
use edwards::{Control, Reader, Visitor};
use lucena::San;

/// The moves of a game's main line, as the standard writes them.
#[derive(Default)]
struct MainLine {
    moves: Vec<String>,
}

impl Visitor<'_> for MainLine {
    type Output = Vec<String>;

    fn san(&mut self, san: San, _token: &[u8]) -> Control {
        self.moves.push(san.to_string());
        Control::Continue
    }

    fn begin_variation(&mut self) -> Control {
        Control::Skip
    }

    fn end_game(&mut self) -> Vec<String> {
        core::mem::take(&mut self.moves)
    }
}

let pgn = b"[Event \"Casual\"]\n\n1. e4 e5 (1... c5) 2. Nf3 1-0\n";
let mut reader = Reader::new(pgn);
assert_eq!(reader.read_game(&mut MainLine::default()), Some(vec!["e4".to_owned(), "e5".to_owned(), "Nf3".to_owned()]));
assert_eq!(reader.read_game(&mut MainLine::default()), None);
```

## What it provides

- **`Reader` and `Visitor`**: the tokens of each game as slices of the input, each move as lucena's `San`. A fault goes to `Visitor::error` and never stops the reading. `Reader::offset` and `Reader::movetext_offset` give where a game and its movetext start.
- **`Replay`**: a visitor that plays a game's main line through lucena, from its `FEN` tag when it has one, and hands each move with the position before it.
- **Moves and `FEN` tags as stored games write them**: `read_word`, `read_refused_word` and `read_fen_tag` read the spellings the standards refuse and real files contain, such as `e2e4`, `Pe4` or a FEN with `_` for spaces.
- **The main line of a game and its hash**, behind the feature `line-hash`, the only one that brings a dependency (`sha2`).

## The main line and its hash

```toml
edwards = { git = "https://github.com/obazin/lucena-project", tag = "v0.1.0", features = ["line-hash"] }
```

```rust
use edwards::{GameStart, main_line, main_line_hash};

let game = b"1. e4 {best by test} e5 (1... c5) 2. Nf3 1-0";
assert_eq!(main_line(GameStart::Standard, game).unwrap(), "e2e4 e7e5 g1f3");

// The SHA-256 of a prefix the caller chooses, then the main line.
let hash = main_line_hash(b"example-v1:", GameStart::Standard, b"1. e4 e5 *").unwrap();
assert_eq!(hash[..4], [0xa1, 0x15, 0x33, 0xd8]);
```

Two games with the same moves give the same text and the same hash, whatever their comments, variations, annotations and spellings. Both are frozen: `crates/edwards/docs/main-line.md` defines them, and the cases of `crates/edwards/tests/fixtures/main_line_cases.json` pin them.

## Documentation

| Document | What it holds |
|---|---|
| `crates/edwards/docs/main-line.md` | The main line of a game as text, and its hash |
| `docs/design.md` | The reader's design, with lucena's |
| `docs/performance.md` | How speed is measured, and the figures against pgn-reader |
| `CHANGELOG.md` | The changes of each version |

## Licence

MIT, see `LICENSE`.
