//! PGN files that are not UTF-8, through every entry point that takes a path.

use luigi::dispatcher::DispatchOptions;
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

/// The bytes of a mapped file are those of a file read.
#[test]
#[expect(unsafe_code, reason = "the test maps a file only it knows")]
fn a_mapped_file_is_read_as_the_others() {
    for (name, content) in [
        ("mapped-latin-1", LATIN_1_GAME),
        ("mapped-utf-8", UTF_8_GAME.as_bytes()),
        ("mapped-empty", b""),
    ] {
        let file = TemporaryFile::new(name, content);
        // SAFETY: the file is this test's own, and nothing writes to it before the value is dropped.
        let mapped = unsafe { PgnFile::open_mapped(&file.0) }.unwrap();
        assert_eq!(mapped.as_bytes(), PgnFile::open(&file.0).unwrap().as_bytes(), "{name}");
    }
}

/// The reader takes a carriage return alone for no end of line, so an escaped line, a `;` comment or a broken tag would take the games after it: each becomes a line feed, whatever the other lines of the file end with.
#[test]
fn a_file_whose_lines_end_with_a_carriage_return_alone_keeps_its_games() {
    let text = "% my games\r[Event \"A\"]\r\r1. e4 ; good\r e5 *\r\r[White a\"]\r[Event \"B\"]\r\r1. e4 {open\r e5 *\r\r[Event \"C\"]\r\r1. d4 *\r";
    let file = TemporaryFile::new("carriage-returns", text.as_bytes());
    let read = PgnFile::open(&file.0).unwrap();
    assert_eq!(read.as_bytes(), text.replace('\r', "\n").as_bytes());
    let games = luigi::slicer::PerGameSlices::new(read.as_bytes()).count();
    assert_eq!(games, 3);

    let mixed = text.to_owned() + "[Event \"D\"]\r\n\r\n*\r\n";
    let file = TemporaryFile::new("both-endings", mixed.as_bytes());
    let read = PgnFile::open(&file.0).unwrap();
    let expected = text.replace('\r', "\n") + "[Event \"D\"]\r\n\r\n*\r\n";
    assert_eq!(read.as_bytes(), expected.as_bytes());
    assert_eq!(luigi::slicer::PerGameSlices::new(read.as_bytes()).count(), 4);

    // Long enough for the carriage return of a line to end a block of the search.
    for shift in 0..2 {
        let long = " ".repeat(shift) + &"*\r\n".repeat(10_000);
        let file = TemporaryFile::new("carriage-return-line-feed", long.as_bytes());
        assert_eq!(PgnFile::open(&file.0).unwrap().as_bytes(), long.as_bytes());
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
    let games: Vec<_> = import_simplified_games_from_pgn(&file.0, DispatchOptions::default())
        .unwrap()
        .flatten()
        .collect();
    assert_eq!(games.len(), 1);
    assert_eq!(games[0].tags().pairs()[0].1, "Champ. de Genève".as_bytes());
    assert_eq!(games[0].tags().pairs()[1].1, "André, José".as_bytes());
    assert_eq!(games[0].movetext(), "1. e4 e5 {très bon} 1-0\n".as_bytes());
}
