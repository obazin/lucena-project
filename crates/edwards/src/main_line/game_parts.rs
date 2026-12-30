//! The tag pairs and the movetext of a game, as the main line reads them.

use crate::start_tags::StartTags;
use crate::tokens::{BYTE_ORDER_MARK, Cursor, TagLine};

/// The parts of a PGN game this module reads.
pub(super) struct GameParts<'a> {
    /// What its tags say of its start.
    pub(super) start: StartTags<'a>,
    /// The first line of the tag that leaves the start in doubt, if one does.
    pub(super) doubtful_tag: Option<&'a [u8]>,
    /// The game, without the byte-order mark it may start with.
    pub(super) game: &'a [u8],
    /// Where the movetext starts in it, after the last tag pair read.
    pub(super) movetext: usize,
}

/// Reads the tag pairs at the start of a game, keeping what they say of its start;
/// the movetext is everything after the last tag pair. A blank line
/// between tags and moves is not required.
///
/// A tag pair is what the [`Reader`](crate::Reader) reads as one, so both see the same `FEN`
/// tag. Where the reader goes on past a tag that may hide something of the
/// start or of the moves, this stops: the movetext starts at that tag, which
/// is no part of a movetext, so the game has no main line.
pub(super) fn split_game(bytes: &[u8]) -> GameParts<'_> {
    let bytes = bytes.strip_prefix(&BYTE_ORDER_MARK).unwrap_or(bytes);
    let mut start = StartTags::new();
    let mut cursor = Cursor::new(bytes, 0);
    let mut movetext = 0;
    loop {
        cursor.skip_blanks();
        if cursor.peek() != Some(b'[') {
            break;
        }
        let open = cursor.offset();
        match cursor.tag() {
            Ok((name, value)) if hides_nothing(name, value) => start.read(name, value),
            Err(_) if pass_over(bytes, open, &mut cursor) => {}
            Ok(_) | Err(_) => break,
        }
        movetext = cursor.offset();
    }
    GameParts {
        start,
        doubtful_tag: doubtful_tag(bytes, &cursor, movetext),
        game: bytes,
        movetext,
    }
}

/// The first line of the tag that leaves the start in doubt, `cursor` standing on the first token after the tags read, which end at `tags_end`: a tag not read, one after comments, or one opening the line after text that follows the last tag on its line, which the reader takes for stray text and not for moves.
fn doubtful_tag<'a>(bytes: &'a [u8], cursor: &Cursor<'a>, tags_end: usize) -> Option<&'a [u8]> {
    let (next, _) = Cursor::new(bytes, tags_end).past_comments();
    let tag = if next.peek() == Some(b'[') {
        next.offset()
    } else {
        TagLine::of(&mut None, cursor, tags_end)
            .filter(TagLine::is_before_tag)
            .map(|line| line.end() + 1)?
    };
    bytes.get(tag..)?.split(|byte| matches!(byte, b'\n' | b'\r')).next()
}

/// Whether a tag pair well read can hold nothing but itself. A value that
/// holds both a quote and a square bracket may have taken what comes after
/// its tag, up to the end of another one; a name that is `FEN` or `Variant`
/// but for its punctuation says something of the start that is not read.
fn hides_nothing(name: &[u8], value: &[u8]) -> bool {
    let takes_more = value.contains(&b'"') && value.iter().any(|byte| matches!(byte, b'[' | b']'));
    !takes_more && (is_start_tag(name) || !spells_start_tag(name))
}

/// Passes over the broken tag opened at `open`, which `cursor` stands after,
/// and says whether it may be: a tag on one line, which another tag pair
/// follows or which holds a quote and ends with its `]`; which holds no
/// other `[`, nor a `]` with anything between it and the tag's quote or end;
/// and which does not name `FEN` or `Variant`.
fn pass_over(bytes: &[u8], open: usize, cursor: &mut Cursor<'_>) -> bool {
    let mut next = cursor.clone();
    next.skip_blanks();
    let before_tag = next.at_tag();
    if !before_tag {
        cursor.skip_line();
    }
    let tag = bytes
        .get(open + 1..cursor.offset())
        .unwrap_or_default()
        .trim_ascii_end();
    let inside = tag.strip_suffix(b"]").unwrap_or(tag);
    let closed = inside.len() < tag.len() && inside.contains(&b'"');
    let quote = inside.iter().position(|&byte| byte == b'"').unwrap_or(inside.len());
    let (name, value) = inside.split_at(quote);
    // The `]` of `[White] "a"]` ends the name, blanks alone between it and the quote.
    let name = if value.is_empty() {
        name
    } else {
        let trimmed = name.trim_ascii_end();
        trimmed.strip_suffix(b"]").unwrap_or(trimmed)
    };
    let holds_more = name
        .iter()
        .chain(value)
        .any(|byte| matches!(byte, b'[' | b']' | b'\n' | b'\r'));
    (before_tag || closed) && !holds_more && !spells_start_tag(tag)
}

/// Whether `name` is that of a tag that says something of the start.
fn is_start_tag(name: &[u8]) -> bool {
    name.eq_ignore_ascii_case(b"FEN") || name.eq_ignore_ascii_case(b"Variant")
}

/// Whether `tag`, a name or what stands between the brackets of a broken tag, may name a tag that says something of the start: its first runs of letters, put together, are that name (`FEN:`, `F.E.N.`, `F E N 4k3/…`, but not `Fenland`).
fn spells_start_tag(tag: &[u8]) -> bool {
    let mut letters = Vec::new();
    for run in tag.split(|byte| !byte.is_ascii_alphabetic()) {
        letters.extend_from_slice(run);
        if is_start_tag(&letters) {
            return true;
        }
        if letters.len() >= b"Variant".len() {
            return false;
        }
    }
    false
}
