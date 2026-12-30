//! The main line of a game as text, and a hash of it (feature `line-hash`).
//!
//! [`main_line`] gives the moves a game was played with as one line of text: each move in UCI notation (`e2e4 e7e5 g1f3`), castling written as the king's two-square move, a promotion with a lowercase suffix. Copies of a game written with different notations, comments, variations, clocks or results give the same text. [`main_line_hash`] is the SHA-256 of that text after a prefix the caller chooses. `crates/edwards/docs/main-line.md` is the full definition; in short:
//!
//! - The start of the game is an argument, [`GameStart`]: the standard position, or a position given as a FEN. A start other than the standard position is written before the moves, as its first four FEN fields.
//! - A main line that does not replay without doubt has no text ([`MainLineError`]): every token of the movetext is accounted for, and an ambiguous move is never guessed.
//!
//! The text depends only on the rules of chess, never on the internals of the move generator (in particular not on Zobrist constants), so that a change of the move generator changes no hash. The conformance suite in `crates/edwards/tests/fixtures/main_line_cases.json` pins the behaviour.
//!
//! This module reads the PGN text itself instead of going through the [`Reader`](crate::Reader): the definition fixes how every token is read, and the text must not change with the leniency of a general reader.

mod error;
mod game_parts;
mod start;
mod tokens;

use lucena::{Move, Position, SanError, Uci};
use sha2::{Digest, Sha256};

pub use error::MainLineError;
pub use start::{GameStart, GameStartError};

use crate::words::{Word, read_word};
use game_parts::split_game;
use start::four_fields;
use tokens::{Token, Tokens};

/// The main line of one PGN game played from `start`, as text: the moves in
/// UCI notation separated by single spaces, after the first four FEN fields of
/// `start` and a space when it is not the standard position.
///
/// `game` is a movetext, or a whole game: tag pairs before the movetext are
/// passed over, and say nothing of the start.
///
/// ```
/// use edwards::{GameStart, main_line};
///
/// let game = b"1. e4 {best by test} e5 (1... c5) 2. Nf3 1-0";
/// assert_eq!(main_line(GameStart::Standard, game).unwrap(), "e2e4 e7e5 g1f3");
///
/// let start = GameStart::from_fen("4k3/8/8/8/8/8/8/4K3 w - - 0 1").unwrap();
/// assert_eq!(main_line(start, b"1. Ke2 *").unwrap(), "4k3/8/8/8/8/8/8/4K3 w - - e1e2");
/// ```
///
/// # Errors
///
/// The reason the main line cannot be read: see [`MainLineError`].
pub fn main_line(start: GameStart, game: &[u8]) -> Result<String, MainLineError> {
    let parts = split_game(game);
    let mut position = start.position();
    let mut text = String::with_capacity((parts.game.len() - parts.movetext) / 2);
    if !start.is_standard() {
        text.push_str(&four_fields(&position));
    }
    let mut played: u32 = 0;
    for token in Tokens::new(parts.game, parts.movetext) {
        let ply = played + 1;
        let token = match token {
            Token::Move(token) => token,
            Token::End => break,
            Token::Unreadable(token) => {
                return Err(MainLineError::Unreadable {
                    ply,
                    token: String::from_utf8_lossy(token).into_owned(),
                });
            }
        };
        let chess_move = resolve(&position, token, ply)?;
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(&Uci::from_move(chess_move).to_string());
        position = position.play_unchecked(chess_move);
        played = ply;
    }
    if played == 0 {
        return Err(MainLineError::NoMoves);
    }
    Ok(text)
}

/// The SHA-256 of `prefix` followed by the [`main_line`] of `game` played from
/// `start`.
///
/// The prefix belongs to the caller: it names what the hash is for and its
/// version, so that two uses of a main line never share a value. A caller that
/// stores the hash keeps its prefix for ever, and keeps as many of the 32
/// bytes as it needs.
///
/// ```
/// use edwards::{GameStart, main_line_hash};
///
/// // printf '%s' 'example-v1:e2e4 e7e5' | sha256sum
/// let hash = main_line_hash(b"example-v1:", GameStart::Standard, b"1. e4 e5 *").unwrap();
/// assert_eq!(hash[..4], [0xa1, 0x15, 0x33, 0xd8]);
/// ```
///
/// # Errors
///
/// The reason the main line cannot be read: see [`MainLineError`].
pub fn main_line_hash(prefix: &[u8], start: GameStart, game: &[u8]) -> Result<[u8; 32], MainLineError> {
    let text = main_line(start, game)?;
    let mut hasher = Sha256::new();
    hasher.update(prefix);
    hasher.update(text.as_bytes());
    let mut hash = [0u8; 32];
    hash.copy_from_slice(&hasher.finalize());
    Ok(hash)
}

/// The token without the annotation marks, check signs and `e.p.` after its
/// move.
fn without_marks(token: &[u8]) -> &[u8] {
    let mut text = token;
    loop {
        text = match text {
            [before @ .., b'!' | b'?' | b'+' | b'#'] => before,
            _ => match text.strip_suffix(b"e.p.") {
                Some(before) => before,
                None => return text,
            },
        };
    }
}

/// The legal move a token designates. The move as written first; when no legal
/// move matches, the same move with the capture sign ignored (a missing or
/// superfluous `x`), accepted only if exactly one legal move matches. A pawn
/// capture names the file it comes from: `d5` is never read as `exd5`.
fn resolve(position: &Position, token: &[u8], ply: u32) -> Result<Move, MainLineError> {
    let text = || String::from_utf8_lossy(token).into_owned();
    let written = match read_word(without_marks(token)) {
        Some(Word::Move(written)) => written,
        Some(Word::NullMove) => return Err(MainLineError::NullMove { ply }),
        None => return Err(MainLineError::Unreadable { ply, token: text() }),
    };
    let found = match written.to_move(position) {
        Err(SanError::Illegal) => written.to_move_ignoring_capture(position),
        found => found,
    };
    found.map_err(|error| match error {
        SanError::Ambiguous => MainLineError::Ambiguous { ply, san: text() },
        _ => MainLineError::Illegal { ply, san: text() },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moves(movetext: &str) -> Result<String, MainLineError> {
        main_line(GameStart::Standard, movetext.as_bytes())
    }

    /// The main line of a game from the start its tags give.
    fn main_line_of(game: &[u8]) -> String {
        main_line(GameStart::of_game(game).unwrap(), game).unwrap()
    }

    #[test]
    fn move_numbers_glued_or_restated_are_skipped() {
        assert_eq!(moves("1.e4 1...e5 2.Nf3 2…Nc6").unwrap(), "e2e4 e7e5 g1f3 b8c6");
    }

    /// Move numbers glued without end are passed over in one go: on the 2 MiB stack a thread has by default, a call for each would exhaust it, and a scan of the rest for each would take hours.
    #[test]
    fn a_million_move_numbers_glued_together_hold_no_move() {
        let movetext = "1.".repeat(1_000_000);
        let outcome = std::thread::Builder::new()
            .stack_size(2 * 1024 * 1024)
            .spawn(move || moves(&movetext))
            .unwrap()
            .join()
            .unwrap();
        assert_eq!(outcome, Err(MainLineError::NoMoves));
    }

    #[test]
    fn annotations_and_nags_are_skipped() {
        assert_eq!(moves("1. e4! $1 e5?! 2. Nf3 !! Nc6 +").unwrap(), "e2e4 e7e5 g1f3 b8c6");
    }

    #[test]
    fn evaluation_signs_written_as_text_are_skipped() {
        assert_eq!(
            moves("1. e4 +/- e5 = 2. Nf3 +/– Nc6 ∞ 3. Bb5 −/+ *").unwrap(),
            "e2e4 e7e5 g1f3 b8c6 f1b5"
        );
        assert_eq!(moves("1. e4 -- 2. d4").unwrap_err(), MainLineError::NullMove { ply: 2 });
    }

    #[test]
    fn text_after_the_result_is_ignored() {
        assert_eq!(moves("1. e4 1-0 garbage").unwrap(), "e2e4");
    }

    #[test]
    fn an_unterminated_comment_is_unreadable() {
        assert_eq!(
            moves("1. e4 { never closed e5").unwrap_err(),
            MainLineError::Unreadable {
                ply: 2,
                token: "{".to_string()
            }
        );
    }

    #[test]
    fn an_unterminated_variation_is_unreadable() {
        assert_eq!(
            moves("1. e4 (1. d4 e5").unwrap_err(),
            MainLineError::Unreadable {
                ply: 2,
                token: "(".to_string()
            }
        );
    }

    #[test]
    fn a_stray_closing_parenthesis_is_unreadable() {
        assert_eq!(
            moves("1. e4 ) e5").unwrap_err(),
            MainLineError::Unreadable {
                ply: 2,
                token: ")".to_string()
            }
        );
    }

    #[test]
    fn tags_without_a_blank_line_before_the_moves() {
        let game = b"[Event \"A\"]\n[White \"W\"]\n1. e4 *\n";
        assert_eq!(main_line_of(game), "e2e4");
    }

    #[test]
    fn escaped_quotes_in_tag_values() {
        let game = b"[Event \"The \\\"Open\\\"\"]\n[Variant \"Standard\"]\n\n1. e4 *\n";
        assert_eq!(main_line_of(game), "e2e4");
    }

    #[test]
    fn a_standard_fen_is_the_standard_start_and_another_is_written_before_the_moves() {
        let standard = b"[SetUp \"1\"]\n[FEN \"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1\"]\n\n1. e4 *";
        assert!(matches!(GameStart::of_game(standard), Ok(GameStart::Standard)));
        assert_eq!(main_line_of(standard), "e2e4");
        let other = b"[SetUp \"1\"]\n[FEN \"4k3/8/8/8/8/8/8/4K3 w - - 0 1\"]\n\n1. Ke2 *";
        assert!(matches!(GameStart::of_game(other), Ok(GameStart::Fen(_))));
        assert_eq!(main_line_of(other), "4k3/8/8/8/8/8/8/4K3 w - - e1e2");
    }

    #[test]
    fn a_variant_has_no_start() {
        let chess960 = b"[Variant \"Chess960\"]\n\n1. e4 *";
        assert_eq!(
            GameStart::of_game(chess960).unwrap_err(),
            GameStartError::Variant {
                name: "Chess960".to_string()
            }
        );
    }

    #[test]
    fn a_fen_that_cannot_be_read_has_no_start() {
        let error = GameStart::from_fen("not a position").unwrap_err();
        assert!(
            matches!(&error, GameStartError::Fen { fen, .. } if fen == "not a position"),
            "{error}"
        );
    }

    #[test]
    fn an_error_reports_its_ply() {
        assert_eq!(moves("1. e4 e5 2. Ke3").unwrap_err().ply(), Some(3));
        assert_eq!(moves("*").unwrap_err().ply(), None);
    }

    #[test]
    fn the_ply_of_an_error_is_counted_from_the_start_of_the_game() {
        let start = GameStart::from_fen("4k3/8/8/8/8/8/8/4K3 b - - 10 40").unwrap();
        assert_eq!(
            main_line(start, b"40... Kd7 41. Ke5").unwrap_err(),
            MainLineError::Illegal {
                ply: 2,
                san: "Ke5".to_string()
            }
        );
    }
}
