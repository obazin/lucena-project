//! The tag pairs and the movetext of a game, as the main line reads them.

/// The parts of a PGN game this module reads.
pub(super) struct GameParts<'a> {
    /// The value of the first `Variant` tag.
    pub(super) variant: Option<String>,
    /// The value of the first `FEN` tag.
    pub(super) start_fen: Option<String>,
    /// Everything after the last tag pair.
    pub(super) movetext: &'a [u8],
}

/// Reads the tag pairs at the start of a game, keeping `Variant` and `FEN`;
/// the movetext is everything after the last tag pair. A blank line
/// between tags and moves is not required.
pub(super) fn split_game(bytes: &[u8]) -> GameParts<'_> {
    let mut parts = GameParts {
        variant: None,
        start_fen: None,
        movetext: &[],
    };
    let mut position = if bytes.starts_with(b"\xef\xbb\xbf") { 3 } else { 0 };
    loop {
        while position < bytes.len() && bytes[position].is_ascii_whitespace() {
            position += 1;
        }
        if position >= bytes.len() || bytes[position] != b'[' {
            break;
        }
        let Some((name, value, end)) = read_tag(bytes, position) else {
            break;
        };
        if name.eq_ignore_ascii_case(b"Variant") && parts.variant.is_none() {
            parts.variant = Some(value);
        } else if name.eq_ignore_ascii_case(b"FEN") && parts.start_fen.is_none() {
            parts.start_fen = Some(value);
        }
        position = end;
    }
    parts.movetext = &bytes[position.min(bytes.len())..];
    parts
}

/// Reads one `[Name "value"]` tag pair starting at `start` (on the `[`).
/// Returns the name, the unescaped value and the position after the `]`.
fn read_tag(bytes: &[u8], start: usize) -> Option<(&[u8], String, usize)> {
    let mut position = start + 1;
    let name_start = position;
    while position < bytes.len() && !bytes[position].is_ascii_whitespace() && bytes[position] != b'"' {
        position += 1;
    }
    let name = &bytes[name_start..position];
    while position < bytes.len() && bytes[position] != b'"' {
        if bytes[position] == b']' || bytes[position] == b'\n' {
            return None;
        }
        position += 1;
    }
    position += 1;
    let mut value = Vec::new();
    while position < bytes.len() && bytes[position] != b'"' {
        if bytes[position] == b'\\' && position + 1 < bytes.len() {
            position += 1;
        }
        value.push(bytes[position]);
        position += 1;
    }
    while position < bytes.len() && bytes[position] != b']' {
        if bytes[position] == b'\n' {
            return None;
        }
        position += 1;
    }
    if position >= bytes.len() {
        return None;
    }
    Some((name, String::from_utf8_lossy(&value).into_owned(), position + 1))
}
