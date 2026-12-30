//! Spellings outside the PGN and FEN standards that are read: a change of the rules or of the reader underneath must not refuse them, nor shift the pairing of tags and movetexts.

use edwards::{GameStart, MainLineError, main_line, main_line_hash, read_fen_tag};
use lucena::FenError;
use luigi::dispatcher::DispatchOptions;
use luigi::simplified_game_batches;

/// The four-field FEN of the position a `[FEN]` tag gives, or why it is refused.
fn start_position(fen: &str) -> Result<String, FenError> {
    read_fen_tag(fen).map(|position| position.epd_with_legal_en_passant().to_string())
}

/// Lowercase hex of `bytes`.
fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut text, byte| {
        // Writing to a String never fails.
        let _ = write!(text, "{byte:02x}");
        text
    })
}

#[test]
fn a_pawn_move_written_with_more_than_its_destination_has_the_same_hash() {
    // printf '%s' 'e2e4 e7e5' | sha256sum
    let expected = "79b1cff4a7ce3bfa5d598ed6d5ef0a9c5f60a6b6b3915ffedc4e50f7a7c4c3fa";
    for movetext in ["1. e4 e5", "1. e2e4 e7e5", "1. Pe4 Pe5", "1. exe4 exe5"] {
        let hash = main_line_hash(b"", GameStart::Standard, movetext.as_bytes()).unwrap();
        assert_eq!(hex(&hash), expected, "{movetext}");
    }
}

#[test]
fn a_pawn_move_from_the_wrong_square_is_illegal() {
    assert_eq!(
        main_line(GameStart::Standard, b"1. e3e4"),
        Err(MainLineError::Illegal {
            ply: 1,
            san: "e3e4".to_string()
        })
    );
}

#[test]
fn both_spellings_of_the_null_move_are_named() {
    for movetext in ["1. e4 --", "1. e4 Z0"] {
        assert_eq!(
            main_line(GameStart::Standard, movetext.as_bytes()),
            Err(MainLineError::NullMove { ply: 2 }),
            "{movetext}"
        );
    }
}

#[test]
fn a_pawn_move_written_with_its_origin_is_replayed() {
    assert_eq!(
        main_line(GameStart::Standard, b"1. e2e4 Pe5 *"),
        main_line(GameStart::Standard, b"1. e4 e5 *")
    );
}

#[test]
fn a_start_position_missing_fields_or_spelled_loosely_is_read() {
    const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR";
    let kings = "4k3/8/8/8/8/8/8/4K3";
    let cases = [
        (kings.to_string(), format!("{kings} w - -")),
        (format!("{kings} b"), format!("{kings} b - -")),
        (format!("{kings} w -"), format!("{kings} w - -")),
        (format!("{START} w QKqk - 0 1"), format!("{START} w KQkq -")),
        (format!("{START} w HAha - 0 1"), format!("{START} w KQkq -")),
        (format!("{START}_w_KQkq_-_0_1"), format!("{START} w KQkq -")),
    ];
    for (start, expected) in cases {
        assert_eq!(start_position(&start), Ok(expected), "{start}");
    }
}

#[test]
fn a_start_position_contradicting_its_board_is_rejected() {
    for start in [
        "4k3/8/8/8/8/8/8/4K3 w KQkq - 0 1",
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w - e3 0 1",
    ] {
        assert!(matches!(start_position(start), Err(FenError::Position(_))), "{start}");
    }
}

#[test]
fn a_result_written_twice_leaves_each_movetext_with_its_own_tags() {
    let pgn = b"[Event \"A\"]\n\n1. e4 1-0 1-0\n\n[Event \"B\"]\n\n1. d4 *\n".to_vec();
    let games: Vec<_> = simplified_game_batches(pgn, DispatchOptions::default())
        .flatten()
        .map(|game| (game.tags().pairs().to_vec(), game.movetext().to_vec()))
        .collect();
    let event = |name: &[u8]| vec![(b"Event".to_vec(), name.to_vec())];
    assert_eq!(
        games,
        vec![
            (event(b"A"), b"1. e4 1-0 1-0\n\n".to_vec()),
            (event(b"B"), b"1. d4 *\n".to_vec()),
        ]
    );
}
