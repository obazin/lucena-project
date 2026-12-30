//! What holds of any bytes read as a SAN: no panic, a text that reads back the same, and in a position a legal move whose SAN reads back to it.

use lucena::{Position, San};

/// Checks `bytes` as a SAN, strictly and leniently, then converted to a move of `position`; the number of moves given.
pub(crate) fn check(bytes: &[u8], position: &Position) -> usize {
    let strict = San::parse_bytes(bytes);
    let lenient = San::parse_bytes_lenient(bytes);
    if let Ok(text) = core::str::from_utf8(bytes) {
        assert_eq!(San::parse(text), strict);
        assert_eq!(San::parse_lenient(text), lenient);
    }
    if let Ok(san) = strict {
        assert_eq!(san.to_string().as_bytes(), bytes);
        assert_eq!(lenient, Ok(san), "{san} read strictly and not leniently");
    }
    let mut given = 0;
    for san in [strict, lenient].into_iter().flatten() {
        assert_eq!(San::parse(&san.to_string()), Ok(san));
        for chess_move in [san.to_move(position), san.to_move_lenient(position)]
            .into_iter()
            .flatten()
        {
            given += 1;
            assert!(
                position.legal_moves().contains(chess_move),
                "{san} at {}",
                position.fen()
            );
            let written = San::from_move(position, chess_move);
            assert_eq!(
                written.to_move(position),
                Ok(chess_move),
                "{san} written as {written} at {}",
                position.fen()
            );
        }
    }
    given
}
