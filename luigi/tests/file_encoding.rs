//! PGN files that are not UTF-8, through every entry point that takes a path.

use luigi::{PgnFile, import_simplified_games_from_pgn};
use std::path::PathBuf;

/// A game in Latin-1: `\xe9` is é and `\xe8` is è (ISO/IEC 8859-1).
const LATIN_1_GAME: &[u8] = b"[Event \"Champ. de Gen\xe8ve\"]\n[White \"Andr\xe9, Jos\xe9\"]\n[Black \"Smith, John\"]\n[Result \"1-0\"]\n\n1. e4 e5 {tr\xe8s bon} 1-0\n";
/// The same game, in UTF-8.
const UTF_8_GAME: &str = "[Event \"Champ. de Genève\"]\n[White \"André, José\"]\n[Black \"Smith, John\"]\n[Result \"1-0\"]\n\n1. e4 e5 {très bon} 1-0\n";

/// A file of the system's temporary directory, removed when dropped.
struct TemporaryFile(PathBuf);

impl TemporaryFile {
    #[expect(
        clippy::unwrap_used,
        reason = "a test helper: a file that cannot be written is a failed test"
    )]
    fn new(name: &str, content: &[u8]) -> Self {
        let path = std::env::temp_dir().join(format!("luigi-{}-{name}.pgn", std::process::id()));
        std::fs::write(&path, content).unwrap();
        Self(path)
    }
}

impl Drop for TemporaryFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[test]
fn a_file_is_read_as_utf_8_whatever_its_encoding() {
    let mut with_mark = vec![0xEF, 0xBB, 0xBF];
    with_mark.extend_from_slice(UTF_8_GAME.as_bytes());
    for (name, content) in [
        ("latin-1", LATIN_1_GAME),
        ("utf-8", UTF_8_GAME.as_bytes()),
        ("utf-8-with-mark", &with_mark),
    ] {
        let file = TemporaryFile::new(name, content);
        let read = PgnFile::open(&file.0).unwrap();
        assert_eq!(std::str::from_utf8(read.as_bytes()), Ok(UTF_8_GAME), "{name}");
    }
}

#[test]
fn an_empty_file_has_no_content() {
    let file = TemporaryFile::new("empty", b"");
    assert_eq!(PgnFile::open(&file.0).unwrap().as_bytes(), b"");
}

#[test]
fn a_simplified_import_gives_the_names_of_a_latin_1_file_in_utf_8() {
    let file = TemporaryFile::new("simplified", LATIN_1_GAME);
    let games: Vec<_> = import_simplified_games_from_pgn(&file.0, None, None)
        .unwrap()
        .flatten()
        .collect();
    assert_eq!(games.len(), 1);
    assert_eq!(games[0].headers[0].1, "Champ. de Genève".as_bytes());
    assert_eq!(games[0].headers[1].1, "André, José".as_bytes());
    assert_eq!(games[0].moves_text, "1. e4 e5 {très bon} 1-0\n".as_bytes());
}
