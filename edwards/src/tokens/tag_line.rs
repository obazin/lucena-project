//! The rest of a line after a tag, which holds either the movetext's start or stray text: what the reader needs to tell them apart, found once a line.

use super::{Cursor, is_whitespace};
use crate::movetext;

/// A line from the end of a tag on it to its line feed, a tag pair opening the next line or not.
///
/// It is kept from one token of the line to the next, and from one game to the next, so that a line of many pieces of text, comments and tags is scanned once and not once a piece.
#[derive(Clone, Debug)]
pub(crate) struct TagLine<'input> {
    /// The offset the line was read from, a tag's end.
    start: usize,
    /// The offset of its line feed, or the input's end.
    end: usize,
    /// Whether a tag pair opens the next line.
    before_tag: bool,
    /// The name of the tag pair opening the next line, when it is read whole.
    next_tag: Option<&'input [u8]>,
    /// The offsets of the line's last word, its glyph left out.
    last_word: (usize, usize),
}

impl<'input> TagLine<'input> {
    /// The line of the tag ending at `tag_end`, unless `cursor` is past it: `kept` when it is that line.
    pub(crate) fn of(kept: &mut Option<Self>, cursor: &Cursor<'input>, tag_end: usize) -> Option<Self> {
        let known = kept.as_ref().filter(|line| (line.start..=line.end).contains(&tag_end));
        let end = known.map_or_else(|| cursor.line_end(tag_end), |line| line.end);
        if cursor.offset > end {
            return None;
        }
        if known.is_none() {
            *kept = Some(TagLine::read(cursor, tag_end, end));
        }
        kept.clone()
    }

    fn read(cursor: &Cursor<'input>, start: usize, end: usize) -> Self {
        let before_tag = cursor.opens_tag(end + 1);
        let next_tag = before_tag
            .then(|| {
                let mut next = cursor.clone();
                next.offset = end;
                next.skip_blanks();
                next.tag().ok().map(|(name, _)| name)
            })
            .flatten();
        let line = cursor.slice(start, end).trim_ascii_end();
        let word = line
            .iter()
            .rposition(|&byte| is_whitespace(byte))
            .map_or(0, |space| space + 1);
        let last_word = line.get(word..).unwrap_or_default();
        TagLine {
            start,
            end,
            before_tag,
            next_tag,
            last_word: (start + word, start + word + movetext::unannotated(last_word).len()),
        }
    }

    /// Whether a tag pair opens the next line.
    pub(crate) const fn is_before_tag(&self) -> bool {
        self.before_tag
    }

    /// The offset of the line feed ending the line, or the input's end.
    #[cfg(feature = "line-hash")]
    pub(crate) const fn end(&self) -> usize {
        self.end
    }

    /// The name of the tag pair opening the next line, when it is read whole.
    pub(crate) const fn next_tag(&self) -> Option<&'input [u8]> {
        self.next_tag
    }

    /// The last word of the line from `cursor`, which stands on it, its glyph left out.
    pub(crate) fn last_word(&self, cursor: &Cursor<'input>) -> &'input [u8] {
        let (start, end) = self.last_word;
        cursor.slice(start.max(cursor.offset), end)
    }

    /// Moves `cursor` past stray text on the line: to the next comment or tag pair on it, which are read as anywhere else, or to its end. A `[` opening no tag is part of the stray text.
    pub(crate) fn skip_stray_text(&self, cursor: &mut Cursor<'input>) {
        while cursor.offset < self.end {
            match cursor.peek() {
                Some(b'{' | b';') => break,
                Some(b'[') if cursor.at_tag() => break,
                _ => cursor.offset += 1,
            }
        }
    }
}
