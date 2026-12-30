//! Per-chunk byte slicer: yields per-game `&[u8]` slices from a chunk
//! aligned at `[Event ` boundaries.
//!
//! Smallest building block in the pipeline: byte slice in, byte slices
//! out. One `Vec<usize>` allocation per chunk for the offset table; no
//! per-game allocation, no threads, no I/O.
//!
//! # Boundary contract
//!
//! The input chunk should start at an `[Event ` marker. Bytes before
//! the first marker are dropped. [`crate::dispatcher`] guarantees this
//! alignment for every chunk it produces.

use bstr::ByteSlice;

/// The 7-byte marker that begins every standard PGN game.
pub const EVENT_MARKER: &[u8] = b"[Event ";

/// Return the byte offsets of every `[Event ` marker in `bytes`, in
/// ascending order. Vectorised via `bstr`; runs at multi-GB/s.
#[must_use]
pub fn find_event_offsets(bytes: &[u8]) -> Vec<usize> {
    bytes.find_iter(EVENT_MARKER).collect()
}

/// Iterator yielding the per-game byte slice for each game in a chunk.
///
/// Construction is O(n) in the chunk size (one `bstr` scan); iteration
/// is O(1) per game. Yielded slices borrow from the chunk.
///
/// # Example
///
/// ```
/// use luigi::slicer::PerGameSlices;
/// let chunk = b"[Event \"A\"]\n\n1. e4 *\n[Event \"B\"]\n\n1. d4 *\n";
/// let games: Vec<&[u8]> = PerGameSlices::new(chunk).collect();
/// assert_eq!(games.len(), 2);
/// assert!(games[0].starts_with(b"[Event \"A\""));
/// assert!(games[1].starts_with(b"[Event \"B\""));
/// ```
pub struct PerGameSlices<'a> {
    chunk: &'a [u8],
    /// Marker offsets plus `chunk.len()` as a trailing sentinel.
    /// `starts[i]..starts[i+1]` is game `i`'s byte range.
    starts: Vec<usize>,
    idx: usize,
}

impl<'a> PerGameSlices<'a> {
    /// Build the offset table for `chunk` and prepare to iterate. See
    /// the module-level boundary contract for handling of leading
    /// bytes before the first marker.
    #[must_use]
    pub fn new(chunk: &'a [u8]) -> Self {
        let mut starts = find_event_offsets(chunk);
        starts.push(chunk.len()); // sentinel: last game's end = chunk end
        Self { chunk, starts, idx: 0 }
    }
}

impl<'a> Iterator for PerGameSlices<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<&'a [u8]> {
        // `self.starts` always contains the sentinel `chunk.len()`, so
        // `len() == 1` means no `[Event ` markers found (no games).
        if self.idx + 1 >= self.starts.len() {
            return None;
        }
        let s = self.starts[self.idx];
        let e = self.starts[self.idx + 1];
        self.idx += 1;
        Some(&self.chunk[s..e])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_chunk_yields_no_games() {
        assert_eq!(PerGameSlices::new(b"").count(), 0);
    }

    #[test]
    fn chunk_with_no_event_marker_yields_no_games() {
        assert_eq!(PerGameSlices::new(b"random text without event marker").count(), 0);
    }

    #[test]
    fn chunk_with_one_game_yields_one_slice_equal_to_chunk() {
        let chunk = b"[Event \"Solo\"]\n\n1. e4 e5 *\n";
        let games: Vec<&[u8]> = PerGameSlices::new(chunk).collect();
        assert_eq!(games.len(), 1);
        assert_eq!(games[0], chunk);
    }

    #[test]
    fn chunk_with_three_games_slices_correctly() {
        let chunk = b"[Event \"A\"]\n[White \"a\"]\n\n1. e4 *\n\n\
                      [Event \"B\"]\n[White \"b\"]\n\n1. d4 *\n\n\
                      [Event \"C\"]\n[White \"c\"]\n\n1. c4 *\n";
        let games: Vec<&[u8]> = PerGameSlices::new(chunk).collect();
        assert_eq!(games.len(), 3);
        for (i, name) in ["A", "B", "C"].iter().enumerate() {
            let expected_prefix = format!("[Event \"{name}\"]");
            assert!(
                games[i].starts_with(expected_prefix.as_bytes()),
                "game {i} should start with {expected_prefix:?}"
            );
        }
    }

    #[test]
    fn leading_garbage_before_first_event_is_dropped() {
        // Mis-aligned input (e.g. BOM, leftover from a bad split): the
        // bytes before the first `[Event ` must be dropped.
        let chunk = b"GARBAGE BYTES\n\n[Event \"Real\"]\n\n1. e4 *\n";
        let games: Vec<&[u8]> = PerGameSlices::new(chunk).collect();
        assert_eq!(games.len(), 1);
        assert_eq!(games[0], b"[Event \"Real\"]\n\n1. e4 *\n");
    }

    #[test]
    fn trailing_bytes_after_last_game_belong_to_that_game() {
        // PGNs often end with trailing newlines; they have no next
        // `[Event ` to split on, so they belong to the last game.
        let chunk = b"[Event \"X\"]\n\n1. e4 e5 *\n\n\n";
        let games: Vec<&[u8]> = PerGameSlices::new(chunk).collect();
        assert_eq!(games.len(), 1);
        assert_eq!(games[0], chunk);
        assert!(games[0].ends_with(b"\n\n\n"));
    }

    #[test]
    fn find_event_offsets_returns_ascending_positions() {
        let chunk = b"[Event \"A\"]\n\n1. e4 *\n[Event \"B\"]\n\n1. d4 *\n";
        let offsets = find_event_offsets(chunk);
        assert_eq!(offsets.len(), 2);
        assert_eq!(offsets[0], 0);
        assert!(offsets[1] > offsets[0]);
        assert_eq!(&chunk[offsets[1]..offsets[1] + 7], EVENT_MARKER);
    }

    #[test]
    fn games_can_be_round_tripped_back_to_chunk() {
        // Concatenating the per-game slices in order reproduces the
        // input chunk byte-for-byte (given aligned input). Any
        // byte-faithful downstream storage relies on this.
        let chunk = b"[Event \"A\"]\n[White \"a\"]\n\n1. e4 *\n\n\
                      [Event \"B\"]\n[White \"b\"]\n\n1. d4 *\n";
        let rebuilt: Vec<u8> = PerGameSlices::new(chunk).flatten().copied().collect();
        assert_eq!(rebuilt, chunk);
    }

    #[test]
    fn handles_event_marker_appearing_inside_a_comment_as_a_false_boundary() {
        // PGN comments can contain "[Event " as text. The byte-literal
        // scan splits on it. Documenting the known limitation; a full
        // PGN tokeniser is the only sound fix.
        let chunk = b"[Event \"A\"]\n\n1. e4 { weird comment with [Event \" inside } *\n";
        let games: Vec<&[u8]> = PerGameSlices::new(chunk).collect();
        assert_eq!(games.len(), 2);
    }
}
