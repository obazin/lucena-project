//! Reading a SAN from its bytes, left to right, to the letter of the PGN standard or with the departures of the lenient reader (`lucena/docs/decisions/0008-san-is-read-strictly-or-leniently.md`): the grammar of [`San::parse_bytes`] and [`San::parse_bytes_lenient`].

use super::{LONGEST, Movement, San, SanSyntaxError, Suffix};
use crate::{CastlingSide, File, Rank, Role, Square};

/// How closely a SAN follows the standard to be read: to the letter, or with the departures [`San::parse_lenient`] lists.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Reading {
    Strict,
    Lenient,
}

/// Reads a SAN from its bytes: the shapes most moves are written in by [`read_common`], inline, any other from left to right by [`read_any`], out of line.
#[inline]
pub(super) fn read(bytes: &[u8], reading: Reading) -> Result<San, SanSyntaxError> {
    match read_common(bytes) {
        Some(san) => Ok(san),
        None => read_any(bytes, reading),
    }
}

/// Reads the shapes most moves of real games are written in, each with or without a `+` or `#` after it: a pawn's advance (`e4`), a pawn's capture onto a next file (`exd5`), a piece's move and capture with no disambiguation (`Nf3`, `Nxe5`). Strict and lenient reading agree on them, and [`read_any`] reads them to the same SAN; `None` for any other bytes, which `read_any` reads.
#[inline]
fn read_common(bytes: &[u8]) -> Option<San> {
    let (body, suffix) = match bytes {
        [body @ .., b'+'] => (body, Some(Suffix::Check)),
        [body @ .., b'#'] => (body, Some(Suffix::Checkmate)),
        body => (body, None),
    };
    let (role, origin, capture, file, rank) = match *body {
        [file, rank] => (Role::Pawn, None, false, file, rank),
        [letter, file, rank] => (PIECE_LETTERS[letter as usize]?, None, false, file, rank),
        [origin @ b'a'..=b'h', b'x', file, rank] => (Role::Pawn, Some(origin), true, file, rank),
        [letter, b'x', file, rank] => (PIECE_LETTERS[letter as usize]?, None, true, file, rank),
        _ => return None,
    };
    let destination = square_of(file, rank)?;
    let origin_file = match origin {
        Some(letter) => Some(capturing_file(letter, destination).ok()??),
        None => None,
    };
    let movement = Movement::Piece {
        role,
        origin_file,
        origin_rank: None,
        capture,
        destination,
        promotion: None,
    };
    Some(San { movement, suffix })
}

/// Reads a SAN of any shape from its bytes, from left to right.
#[inline(never)]
fn read_any(bytes: &[u8], reading: Reading) -> Result<San, SanSyntaxError> {
    let Some(&first) = bytes.first() else {
        return Err(SanSyntaxError::Empty);
    };
    if bytes.len() > LONGEST {
        return Err(SanSyntaxError::Length);
    }
    if bytes == b"--" {
        return Err(SanSyntaxError::NullMove);
    }
    let (movement, rest) = match first {
        b'O' => read_castling(bytes, b'O')?,
        b'0' if reading == Reading::Lenient => read_castling(bytes, b'0')?,
        b'K' | b'Q' | b'R' | b'B' | b'N' => read_piece_move(piece_role(first), bytes.get(1..).unwrap_or_default())?,
        b'A'..=b'Z' => return Err(SanSyntaxError::Role),
        b'a'..=b'h' => read_pawn_move(bytes, reading)?,
        b'x' => return Err(SanSyntaxError::CaptureMarker),
        _ => return Err(SanSyntaxError::Destination),
    };
    let suffix = match rest {
        [] => None,
        [b'+'] => Some(Suffix::Check),
        [b'#'] => Some(Suffix::Checkmate),
        _ => return Err(SanSyntaxError::Suffix),
    };
    Ok(San { movement, suffix })
}

/// The role each byte names as a piece letter, `K`, `Q`, `R`, `B` or `N`, `None` for any other: one load instead of a branch on the letter.
const PIECE_LETTERS: [Option<Role>; 256] = {
    let mut roles = [None; 256];
    roles[b'K' as usize] = Some(Role::King);
    roles[b'Q' as usize] = Some(Role::Queen);
    roles[b'R' as usize] = Some(Role::Rook);
    roles[b'B' as usize] = Some(Role::Bishop);
    roles[b'N' as usize] = Some(Role::Knight);
    roles
};

/// The role a piece letter names, the knight for any byte but `K`, `Q`, `R` and `B`.
const fn piece_role(letter: u8) -> Role {
    match letter {
        b'K' => Role::King,
        b'Q' => Role::Queen,
        b'R' => Role::Rook,
        b'B' => Role::Bishop,
        _ => Role::Knight,
    }
}

/// Reads `O-O` or `O-O-O` at the start of `bytes`, written with `letter` (`O`, or `0` read leniently), and what follows it.
fn read_castling(bytes: &[u8], letter: u8) -> Result<(Movement, &[u8]), SanSyntaxError> {
    let (side, rest) = match *bytes {
        [first, b'-', second, b'-', third, ref rest @ ..] if [first, second, third] == [letter; 3] => {
            (CastlingSide::Queen, rest)
        }
        [first, b'-', second, ref rest @ ..] if [first, second] == [letter; 2] => (CastlingSide::King, rest),
        _ => return Err(SanSyntaxError::Castling),
    };
    if let Some(b'-' | b'O' | b'0') = rest.first() {
        return Err(SanSyntaxError::Castling);
    }
    Ok((Movement::Castling(side), rest))
}

/// The parts of a move written before its suffix: the origin written (the bytes before the destination, its `x` removed), whether it is a capture, the destination, and what follows it.
struct Body<'text> {
    origin: &'text [u8],
    capture: bool,
    destination: Square,
    rest: &'text [u8],
}

/// Splits `bytes` at the destination: the last file and rank of their leading run of lowercase letters and digits, with the `x` before it.
///
/// The run takes in stray letters and digits, so that one in the origin is a fault of the origin, not a missing destination.
fn split_body(bytes: &[u8]) -> Result<Body<'_>, SanSyntaxError> {
    let length = bytes
        .iter()
        .position(|byte| !matches!(byte, b'a'..=b'z' | b'0'..=b'9'))
        .unwrap_or(bytes.len());
    let run = bytes.get(..length).unwrap_or_default();
    let found = run
        .windows(2)
        .rposition(|pair| matches!(pair, [b'a'..=b'h', b'1'..=b'8']));
    let Some(file_at) = found else {
        return Err(if run.contains(&b'x') {
            SanSyntaxError::CaptureMarker
        } else {
            SanSyntaxError::Destination
        });
    };
    let (Some(&file), Some(&rank)) = (bytes.get(file_at), bytes.get(file_at + 1)) else {
        return Err(SanSyntaxError::Destination);
    };
    let Some(destination) = square_of(file, rank) else {
        return Err(SanSyntaxError::Destination);
    };
    let before = bytes.get(..file_at).unwrap_or_default();
    let rest = bytes.get(file_at + 2..).unwrap_or_default();
    if rest.first() == Some(&b'x') {
        return Err(SanSyntaxError::CaptureMarker);
    }
    let (origin, capture) = match before {
        [origin @ .., b'x'] => (origin, true),
        origin => (origin, false),
    };
    if origin.contains(&b'x') {
        return Err(SanSyntaxError::CaptureMarker);
    }
    Ok(Body {
        origin,
        capture,
        destination,
        rest,
    })
}

/// The square a file letter and a rank digit name, as bytes.
const fn square_of(file: u8, rank: u8) -> Option<Square> {
    match (File::from_letter(file as char), Rank::from_digit(rank as char)) {
        (Some(file), Some(rank)) => Some(Square::new(file, rank)),
        _ => None,
    }
}

/// Reads the move of the piece of `role` from the bytes after its letter.
fn read_piece_move(role: Role, bytes: &[u8]) -> Result<(Movement, &[u8]), SanSyntaxError> {
    let body = split_body(bytes)?;
    let (origin_file, origin_rank) = match *body.origin {
        [] => (None, None),
        [byte] => match (File::from_letter(byte as char), Rank::from_digit(byte as char)) {
            (Some(file), _) => (Some(file), None),
            (_, Some(rank)) => (None, Some(rank)),
            _ => return Err(SanSyntaxError::Disambiguation),
        },
        [file, rank] => match (File::from_letter(file as char), Rank::from_digit(rank as char)) {
            (Some(file), Some(rank)) => (Some(file), Some(rank)),
            _ => return Err(SanSyntaxError::Disambiguation),
        },
        _ => return Err(SanSyntaxError::Disambiguation),
    };
    if let Some(b'=' | b'Q' | b'R' | b'B' | b'N' | b'q' | b'r' | b'b' | b'n') = body.rest.first() {
        return Err(SanSyntaxError::Promotion);
    }
    let movement = Movement::Piece {
        role,
        origin_file,
        origin_rank,
        capture: body.capture,
        destination: body.destination,
        promotion: None,
    };
    Ok((movement, body.rest))
}

/// Reads a pawn's move: an advance, or a capture written with the origin's file, then its promotion; read leniently, a capture without `x` and a promotion without `=` or in lowercase.
fn read_pawn_move(bytes: &[u8], reading: Reading) -> Result<(Movement, &[u8]), SanSyntaxError> {
    let body = split_body(bytes)?;
    let origin_file = match (body.origin, body.capture) {
        ([], false) => None,
        ([file], true) => capturing_file(*file, body.destination)?,
        ([file], false) if reading == Reading::Lenient => capturing_file(*file, body.destination)?,
        ([], true) | ([_], false) => return Err(SanSyntaxError::CaptureMarker),
        _ => return Err(SanSyntaxError::Disambiguation),
    };
    let (promotion, rest) = match body.rest {
        [b'=', letter, rest @ ..] => (Some(promotion_role(*letter, reading)?), rest),
        [
            letter @ (b'Q' | b'R' | b'B' | b'N' | b'q' | b'r' | b'b' | b'n'),
            rest @ ..,
        ] if reading == Reading::Lenient => (Some(promotion_role(*letter, reading)?), rest),
        [
            b'=' | b'Q' | b'R' | b'B' | b'N' | b'K' | b'P' | b'q' | b'r' | b'b' | b'n' | b'k' | b'p',
            ..,
        ] => {
            return Err(SanSyntaxError::Promotion);
        }
        rest => (None, rest),
    };
    if promotion.is_some() && !matches!(body.destination.rank(), Rank::First | Rank::Eighth) {
        return Err(SanSyntaxError::Promotion);
    }
    let movement = Movement::Piece {
        role: Role::Pawn,
        origin_file,
        origin_rank: None,
        // A pawn written with its origin's file captures, with or without the x.
        capture: origin_file.is_some(),
        destination: body.destination,
        promotion,
    };
    Ok((movement, rest))
}

/// The file a pawn captures from onto `destination`: one next to the destination's (FIDE Laws, Article 3.7.2).
fn capturing_file(letter: u8, destination: Square) -> Result<Option<File>, SanSyntaxError> {
    match File::from_letter(letter as char) {
        Some(file) if file.index().abs_diff(destination.file().index()) == 1 => Ok(Some(file)),
        _ => Err(SanSyntaxError::Disambiguation),
    }
}

/// The role a promotion letter names: `Q`, `R`, `B` or `N`, and read leniently their lowercase letters too.
const fn promotion_role(letter: u8, reading: Reading) -> Result<Role, SanSyntaxError> {
    let letter = match reading {
        Reading::Lenient => letter.to_ascii_uppercase(),
        Reading::Strict => letter,
    };
    match letter {
        b'Q' => Ok(Role::Queen),
        b'R' => Ok(Role::Rook),
        b'B' => Ok(Role::Bishop),
        b'N' => Ok(Role::Knight),
        _ => Err(SanSyntaxError::Promotion),
    }
}

#[cfg(test)]
mod tests {
    use super::{Reading, read_any, read_common};

    /// The bytes a SAN is written with, and some it is not: files and ranks inside and outside the board, the piece letters, castling, promotion, the suffixes.
    const ALPHABET: &[u8] = b"abdeghix12789KQRBNPO-=+#";

    /// Every word of `length` bytes from [`ALPHABET`], given in turn to `check`.
    fn each_word(length: usize, check: &mut impl FnMut(&[u8])) {
        let mut indices = vec![0; length];
        let mut word = vec![0; length];
        loop {
            for (byte, &index) in word.iter_mut().zip(&indices) {
                *byte = ALPHABET[index];
            }
            check(&word);
            let Some(position) = indices.iter().rposition(|&index| index + 1 < ALPHABET.len()) else {
                return;
            };
            indices[position] += 1;
            for index in &mut indices[position + 1..] {
                *index = 0;
            }
        }
    }

    /// The common shapes are read by the short way, and to the SAN the reading of any shape gives them: for every word of up to five bytes of the alphabet, whatever `read_common` reads, `read_any` reads to the same SAN, strictly and leniently.
    #[test]
    fn the_common_shapes_read_as_any_shape_reads_them() {
        let mut common = 0;
        for length in 0..=5 {
            each_word(length, &mut |word| {
                if let Some(san) = read_common(word) {
                    common += 1;
                    for reading in [Reading::Strict, Reading::Lenient] {
                        assert_eq!(read_any(word, reading), Ok(san), "{}", word.escape_ascii());
                    }
                }
            });
        }
        for word in [&b"e4"[..], b"exd5", b"Nf3", b"Nxe5+", b"Kxh1#", b"a8", b"hxg1"] {
            assert!(
                read_common(word).is_some(),
                "{} read the short way",
                word.escape_ascii()
            );
        }
        // The alphabet's 24 squares, files a, b, d, e, g and h by ranks 1, 2, 7 and 8, each with no suffix, `+` or `#`: pawn moves 24 × 3, pawn captures from the 6 next files of the alphabet 6 × 4 × 3, piece moves and captures 5 × 24 × 2 × 3.
        assert_eq!(common, 72 + 72 + 720);
    }
}
