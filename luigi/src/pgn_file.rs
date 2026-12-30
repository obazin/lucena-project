//! A PGN file opened as UTF-8, whatever its encoding.

use crate::text_encoding::to_utf8;
use memmap2::Mmap;
use std::borrow::Cow;
use std::fs::File;
use std::io;
use std::path::Path;

/// The content of a PGN file, as UTF-8 whatever the encoding of the file.
///
/// PGN collections are often in Latin-1 or another legacy encoding, whose
/// accented names are not UTF-8. A file that is UTF-8 is mapped, not copied; any
/// other is decoded in memory, which takes at least the size of the file.
///
/// ```no_run
/// let file = luigi::PgnFile::open("games.pgn")?;
/// for tags in luigi::extract_tags_in_games(file.as_bytes()) {
///     // …
/// }
/// # Ok::<(), std::io::Error>(())
/// ```
#[derive(Debug)]
pub struct PgnFile {
    content: Content,
}

#[derive(Debug)]
enum Content {
    /// A UTF-8 file, whose text starts after its byte-order mark, if any.
    Mapped { map: Mmap, start: usize },
    /// The text of a file in another encoding.
    Decoded(Vec<u8>),
}

impl PgnFile {
    /// Opens the file at `path`.
    ///
    /// # Errors
    ///
    /// When the file cannot be opened or mapped.
    pub fn open(path: impl AsRef<Path>) -> io::Result<Self> {
        Self::from_file(&File::open(path)?)
    }

    /// Reads a file already open, from its start.
    ///
    /// # Errors
    ///
    /// When the file cannot be mapped.
    #[expect(unsafe_code, reason = "a file is mapped into memory: see the comment at the call")]
    pub fn from_file(file: &File) -> io::Result<Self> {
        // SAFETY: the map is read only and owned by the value returned. This
        // process does not change the file; a change by another one would break
        // the invariant, the usual caveat of a mapped file.
        let map = unsafe { Mmap::map(file)? };
        let start = match to_utf8(&map).0 {
            Cow::Owned(text) => {
                return Ok(Self {
                    content: Content::Decoded(text),
                });
            }
            Cow::Borrowed(text) => map.len() - text.len(),
        };
        Ok(Self {
            content: Content::Mapped { map, start },
        })
    }

    /// The content, in UTF-8.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        match &self.content {
            Content::Mapped { map, start } => &map[*start..],
            Content::Decoded(text) => text,
        }
    }
}

impl AsRef<[u8]> for PgnFile {
    fn as_ref(&self) -> &[u8] {
        self.as_bytes()
    }
}
