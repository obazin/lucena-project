//! A PGN file opened as UTF-8, whatever its encoding.

use std::borrow::Cow;
use std::fs::File;
use std::io::{self, Read, Seek};
use std::ops::Deref;
use std::path::Path;

use memmap2::Mmap;
#[cfg(unix)]
use memmap2::MmapMut;

use crate::parallel::{self, PART, threads_for};
use crate::text_encoding::to_utf8;

/// The most threads that read a file: past them, the system gives its bytes more slowly.
const READING_THREADS: usize = 4;

/// The most threads that look for carriage returns.
const SEARCHING_THREADS: usize = 8;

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
    /// A UTF-8 file, mapped, or the memory several threads read it into.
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
    /// Reads the file at `path`. Several threads check a large one and, on Unix, read it. A path that names a file already open, as `/dev/stdin` may, is read from where that file stands.
    ///
    /// # Errors
    ///
    /// When the file cannot be opened or read.
    pub fn open(path: impl AsRef<Path>) -> io::Result<Self> {
        Ok(Self::of(read(&File::open(path)?)?))
    }

    /// Reads a file already open, from its start to its end, where it is left.
    ///
    /// # Errors
    ///
    /// When the file cannot be read.
    pub fn from_file(mut file: &File) -> io::Result<Self> {
        file.rewind()?;
        Ok(Self::of(read(file)?))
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

/// The bytes of `file` from where it stands to its end, where it is left.
fn read(mut file: &File) -> io::Result<Content> {
    // A path may name a file already open and partly read, as `/dev/stdin` does: only one at its start is read in parts.
    let length = match file.metadata() {
        Ok(metadata) if metadata.is_file() && file.stream_position().is_ok_and(|place| place == 0) => metadata.len(),
        _ => 0,
    };
    let length = usize::try_from(length).unwrap_or_default();
    if let Some(memory) = read_in_parts(file, length, PART, threads_for(length, READING_THREADS))? {
        return Ok(Content::Mapped(memory));
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(Content::Read(bytes))
}

/// The `length` bytes of a large `file` standing at its start, its parts of `part` bytes read by several threads.
///
/// None, the file left at its start, when it is small, when the memory or a part is refused, or when it has another length by then: it is then to be read from its start to its end. The memory is asked of the system, which gives it zeroed or answers with an error, where a vector of zeros ends the program.
#[cfg(unix)]
fn read_in_parts(mut file: &File, length: usize, part: usize, threads: usize) -> io::Result<Option<Mmap>> {
    use std::io::SeekFrom;
    use std::os::unix::fs::FileExt;

    let threads = threads.min(length / part.max(1));
    if threads < 2 {
        return Ok(None);
    }
    let Ok(mut memory) = MmapMut::map_anon(length) else {
        return Ok(None);
    };
    let parts = memory.chunks_mut(part).zip((0_u64..).step_by(part));
    if parallel::any(threads, parts, |(part, offset)| {
        file.read_exact_at(part, offset).is_err()
    }) {
        return Ok(None);
    }
    // No part moved in the file.
    let end = file.seek(SeekFrom::End(0))?;
    if usize::try_from(end) == Ok(length)
        && let Ok(memory) = memory.make_read_only()
    {
        return Ok(Some(memory));
    }
    file.rewind()?;
    Ok(None)
}

/// None: the standard library reads a file at a place without moving in it on Unix alone.
#[cfg(not(unix))]
#[expect(clippy::unnecessary_wraps, reason = "the signature is the one of Unix")]
const fn read_in_parts(_: &File, _: usize, _: usize, _: usize) -> io::Result<Option<Mmap>> {
    Ok(None)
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

/// Whether a carriage return of `text` has no line feed after it. Every file is searched, so a block of it is counted whole, many bytes at once, before the next, and a large one by several threads.
fn has_lone_carriage_return(text: &[u8]) -> bool {
    const BLOCK: usize = 4096;
    let following = text.get(1..).unwrap_or_default();
    let lone = |byte: u8, next: u8| u8::from(byte == b'\r') & u8::from(next != b'\n');
    let has_lone = |(bytes, next): (&[u8], &[u8])| {
        bytes.chunks(BLOCK).zip(next.chunks(BLOCK)).any(|(bytes, next)| {
            let found = bytes
                .iter()
                .zip(next)
                .fold(0, |found, (&byte, &next)| found | lone(byte, next));
            found != 0
        })
    };
    let threads = threads_for(text.len(), SEARCHING_THREADS);
    text.last() == Some(&b'\r') || parallel::any(threads, text.chunks(PART).zip(following.chunks(PART)), has_lone)
}

impl AsRef<[u8]> for PgnFile {
    fn as_ref(&self) -> &[u8] {
        self.as_bytes()
    }
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::io::{Seek, SeekFrom, Write};

    use super::{PART, PgnFile, has_lone_carriage_return, read, read_in_parts};

    /// A file without a name holding `content`, gone when dropped.
    fn file(content: &[u8]) -> File {
        let mut file = tempfile::tempfile().unwrap();
        file.write_all(content).unwrap();
        file
    }

    /// 100,003 bytes, no two parts of which are the same.
    fn content() -> Vec<u8> {
        (0..100_003_u32)
            .map(|number| number.to_le_bytes()[usize::try_from(number % 3).unwrap()])
            .collect()
    }

    #[test]
    fn a_file_read_in_parts_is_the_file() {
        let content = content();
        let mut file = file(&content);
        for part in [1_000, 1_024, 33_333, 50_001, 100_003, 200_000] {
            let parts: std::collections::HashSet<&[u8]> = content.chunks(part).collect();
            assert_eq!(parts.len(), content.len().div_ceil(part), "the parts of {part} differ");
            file.rewind().unwrap();
            let memory = read_in_parts(&file, content.len(), part, 4).unwrap();
            let is_large = cfg!(unix) && content.len() / part >= 2;
            assert_eq!(memory.is_some(), is_large, "parts of {part}");
            assert!(memory.is_none_or(|memory| memory[..] == content), "parts of {part}");
            let place = if is_large { content.len() } else { 0 };
            assert_eq!(file.stream_position().unwrap(), u64::try_from(place).unwrap());
        }
    }

    /// A file that grew or was cut since its length was asked is left at its start, to be read whole.
    #[test]
    fn a_file_of_another_length_is_not_read_in_parts() {
        let content = content();
        let mut file = file(&content);
        for length in [content.len() - 1, content.len() + 1, 2 * content.len()] {
            file.rewind().unwrap();
            assert!(read_in_parts(&file, length, 10_000, 4).unwrap().is_none(), "{length}");
            assert_eq!(file.stream_position().unwrap(), 0, "{length}");
        }
    }

    /// A path may name a file already open and partly read: what was read of it is not read again.
    #[test]
    fn a_large_file_is_read_from_where_it_stands() {
        let content = content().repeat(3 * PART / 100_003 + 1);
        let mut file = file(&content);
        for place in [0, 1, PART, content.len()] {
            file.seek(SeekFrom::Start(u64::try_from(place).unwrap())).unwrap();
            assert!(read(&file).unwrap()[..] == content[place..], "from {place}");
            assert_eq!(file.stream_position().unwrap(), u64::try_from(content.len()).unwrap());
        }
    }

    /// A file of several parts, by each way to open it, is left at its end.
    #[test]
    fn a_large_file_is_opened_whole() {
        let mut text = "[Event \"é\"]\r\n\r\n1. e4 *\r\n".repeat(PART / 10);
        text.push_str("the end");
        let named = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(named.path(), &text).unwrap();
        assert!(PgnFile::open(named.path()).unwrap().as_bytes() == text.as_bytes());
        let mut file = File::open(named.path()).unwrap();
        assert!(PgnFile::from_file(&file).unwrap().as_bytes() == text.as_bytes());
        assert_eq!(file.stream_position().unwrap(), u64::try_from(text.len()).unwrap());
    }

    /// A carriage return at the end of a part has its line feed at the start of the next one.
    #[test]
    fn a_carriage_return_between_two_parts_is_judged_with_what_follows() {
        let mut text = vec![b'a'; 3 * PART];
        text[PART - 1] = b'\r';
        text[PART] = b'\n';
        assert!(!has_lone_carriage_return(&text));
        text[PART] = b'a';
        assert!(has_lone_carriage_return(&text));
        text[PART - 1] = b'a';
        *text.last_mut().unwrap() = b'\r';
        assert!(has_lone_carriage_return(&text));
    }
}
