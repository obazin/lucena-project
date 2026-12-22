//! The result of a game, as its movetext ends.

/// The game termination marker that ends a movetext (PGN standard, section 8.2.6).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum GameResult {
    /// `1-0`: White wins.
    WhiteWins,
    /// `0-1`: Black wins.
    BlackWins,
    /// `1/2-1/2`: a draw.
    Draw,
    /// `*`: the game goes on, was abandoned, or its result is unknown.
    Unknown,
}

impl GameResult {
    /// The result a movetext token stands for, if it is one.
    pub(crate) fn from_token(token: &[u8]) -> Option<GameResult> {
        match token {
            b"1-0" => Some(GameResult::WhiteWins),
            b"0-1" => Some(GameResult::BlackWins),
            b"1/2-1/2" => Some(GameResult::Draw),
            b"*" => Some(GameResult::Unknown),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::GameResult;

    /// The four markers of section 8.2.6, and tokens that only look like them.
    #[test]
    fn the_four_markers_are_results() {
        assert_eq!(GameResult::from_token(b"1-0"), Some(GameResult::WhiteWins));
        assert_eq!(GameResult::from_token(b"0-1"), Some(GameResult::BlackWins));
        assert_eq!(GameResult::from_token(b"1/2-1/2"), Some(GameResult::Draw));
        assert_eq!(GameResult::from_token(b"*"), Some(GameResult::Unknown));
        for token in [&b"1-1"[..], b"1/2", b"0-0", b"**", b"1-0-", b""] {
            assert_eq!(GameResult::from_token(token), None);
        }
    }
}
