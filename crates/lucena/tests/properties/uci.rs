//! What holds of any bytes read as a UCI move or as the name of a square: no panic, a text that reads back the same, and in a position a legal move written as the same UCI.

use lucena::{Position, Square, Uci};

/// Checks `bytes` as a UCI move, converted to a move of `position`, and as the name of a square; the number of moves given.
pub(crate) fn check(bytes: &[u8], position: &Position) -> usize {
    if let Ok(text) = core::str::from_utf8(bytes) {
        assert_eq!(Uci::parse(text), Uci::parse_bytes(bytes));
        if let Ok(square) = text.parse::<Square>() {
            assert_eq!(square.to_string(), text);
        }
    }
    let Ok(uci) = Uci::parse_bytes(bytes) else {
        return 0;
    };
    let written = uci.to_string();
    assert_eq!(written.as_bytes(), bytes);
    assert_eq!(Uci::parse(&written), Ok(uci));
    let Ok(chess_move) = uci.to_move(position) else {
        return 0;
    };
    assert!(
        position.legal_moves().contains(chess_move),
        "{uci} at {}",
        position.fen()
    );
    assert_eq!(Uci::from_move(chess_move), uci);
    1
}
