//! A PGN file opened as UTF-8, whatever its encoding.

use std::borrow::Cow;
use std::fs::File;
use std::io::{self, Read, Seek};
use std::ops::Deref;
use std::path::Path;

use memmap2::Mmap;

use crate::text_encoding::to_utf8;

/// The content of a PGN file, as UTF-8 whatever the encoding of the file.
///
/// PGN collections are often in Latin-1 or another legacy encoding, whose accented names are not UTF-8. The file is read into memory, and decoded there when it is not UTF-8. [`PgnFile::open_mapped`] maps it instead, for a file larger than the memory a program wants to give it.
///
/// The PGN reader ends a line at a line feed. A carriage return alone, which ends the lines of old Macintosh files, becomes one.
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
    /// Where the text starts, after a byte-order mark.
    start: usize,
}

#[derive(Debug)]
enum Content {
    /// The bytes of the file, or its text when it is in another encoding.
    Read(Vec<u8>),
    /// A UTF-8 file, mapped.
    Mapped(Mmap),
}

impl Deref for Content {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        match self {
            Content::Read(bytes) => bytes,
            Content::Mapped(map) => map,
        }
    }
}

impl PgnFile {
    /// Reads the file at `path`.
    ///
    /// # Errors
    ///
    /// When the file cannot be opened or read.
    pub fn open(path: impl AsRef<Path>) -> io::Result<Self> {
        Ok(Self::of(Content::Read(std::fs::read(path)?)))
    }

    /// Reads a file already open, from its start to its end, where it is left.
    ///
    /// # Errors
    ///
    /// When the file cannot be read.
    pub fn from_file(mut file: &File) -> io::Result<Self> {
        file.rewind()?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        Ok(Self::of(Content::Read(bytes)))
    }

    /// Maps the file at `path` into memory, its pages read as they are used: a UTF-8 file is not copied. A file in another encoding, or with lines ended by a carriage return alone, is read into memory, as [`PgnFile::open`] does.
    ///
    /// # Errors
    ///
    /// When the file cannot be opened or mapped.
    ///
    /// # Safety
    ///
    /// Nothing, in this program or another, may write to the file or shorten it from the call until the value is dropped, wherever it was moved (dropping [`SimplifiedGameBatches`](crate::SimplifiedGameBatches) drops the text it was given): its bytes are given as a `&[u8]`, which must not change, and reading past the end of a file cut short ends the program. A program that does not control the file calls [`PgnFile::open`].
    #[expect(
        unsafe_code,
        reason = "a file is mapped into memory, under a condition only the caller can meet"
    )]
    // SAFETY: the condition of the call is the `# Safety` section above.
    pub unsafe fn open_mapped(path: impl AsRef<Path>) -> io::Result<Self> {
        let file = File::open(path)?;
        // SAFETY: the map is read only, and the caller answers for the file not changing while it lives.
        let map = unsafe { Mmap::map(&file)? };
        Ok(Self::of(Content::Mapped(map)))
    }

    /// The text of `content`, decoded unless it is UTF-8.
    fn of(content: Content) -> Self {
        let text = match with_line_feeds(to_utf8(&content).0) {
            // The text is the end of the content.
            Cow::Borrowed(text) => Err(content.len() - text.len()),
            Cow::Owned(text) => Ok(text),
        };
        match text {
            Ok(text) => PgnFile {
                content: Content::Read(text),
                start: 0,
            },
            Err(start) => PgnFile { content, start },
        }
    }

    /// The content, in UTF-8.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        self.content.get(self.start..).unwrap_or_default()
    }
}

/// `text`, each carriage return that no line feed follows made one.
fn with_line_feeds(text: Cow<'_, [u8]>) -> Cow<'_, [u8]> {
    if !has_lone_carriage_return(&text) {
        return text;
    }
    let mut text = text.into_owned();
    let mut rest = text.as_mut_slice();
    while let Some((byte, after)) = rest.split_first_mut() {
        if *byte == b'\r' && after.first() != Some(&b'\n') {
            *byte = b'\n';
        }
        rest = after;
    }
    Cow::Owned(text)
}

/// Whether a carriage return of `text` has no line feed after it. Every file is searched, so a block of it is counted whole, many bytes at once, before the next.
fn has_lone_carriage_return(text: &[u8]) -> bool {
    const BLOCK: usize = 4096;
    let following = text.get(1..).unwrap_or_default();
    let lone = |byte: u8, next: u8| u8::from(byte == b'\r') & u8::from(next != b'\n');
    text.last() == Some(&b'\r')
        || text.chunks(BLOCK).zip(following.chunks(BLOCK)).any(|(bytes, next)| {
            let found = bytes
                .iter()
                .zip(next)
                .fold(0, |found, (&byte, &next)| found | lone(byte, next));
            found != 0
        })
}

impl AsRef<[u8]> for PgnFile {
    fn as_ref(&self) -> &[u8] {
        self.as_bytes()
    }
}
