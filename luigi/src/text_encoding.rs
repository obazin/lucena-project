//! Text encoding of PGN input: every PGN is searched as UTF-8.
//!
//! PGN files in the wild are often not UTF-8: old collections and many
//! database exports use Latin-1 / Windows-1252, Central-European ones
//! Windows-1250, Russian ones Windows-1251. [`to_utf8`] turns any of them into
//! UTF-8 before it is parsed:
//!
//! 1. A byte-order mark (UTF-8, UTF-16LE, UTF-16BE) decides the encoding.
//! 2. Otherwise valid UTF-8 (which includes plain ASCII) is used as is,
//!    without copying.
//! 3. Otherwise the legacy encoding is detected with `chardetng` (the
//!    detector Firefox uses) and decoded with `encoding_rs`.
//!
//! Only lines holding non-ASCII bytes tell encodings apart, so the detector
//! sees those alone, up to [`DETECTION_SAMPLE_LIMIT`] bytes: detection stays
//! fast on multi-gigabyte files whose accented names are rare. One guess
//! decodes the whole file, so a file mixing encodings (say, UTF-8 games
//! appended to a Windows-1252 collection) keeps all its games and moves, but
//! the minority games get garbled accented names.

use std::borrow::Cow;

use chardetng::{EncodingDetector, Iso2022JpDetection, Utf8Detection};
use encoding_rs::{Encoding, UTF_8};

/// Bytes of non-ASCII lines fed to the encoding detector, at most: far more
/// than a confident guess needs.
const DETECTION_SAMPLE_LIMIT: usize = 1024 * 1024;

/// The PGN `bytes` as UTF-8, together with the encoding they were read as.
/// Valid UTF-8 is borrowed, not copied, without its byte-order mark: a borrowed
/// text is always the end of `bytes`. In a file that is UTF-8 but for a few
/// lines, those lines alone are decoded.
pub(crate) fn to_utf8(bytes: &[u8]) -> (Cow<'_, [u8]>, &'static Encoding) {
    if let Some((encoding, byte_order_mark_length)) = Encoding::for_bom(bytes) {
        return (decode(encoding, &bytes[byte_order_mark_length..]), encoding);
    }
    if std::str::from_utf8(bytes).is_ok() {
        return (Cow::Borrowed(bytes), UTF_8);
    }
    if is_mostly_utf8(bytes) {
        return (Cow::Owned(decode_stray_lines(bytes)), UTF_8);
    }
    let encoding = detect_legacy_encoding(bytes);
    (decode(encoding, bytes), encoding)
}

/// Whether most of the lines with an accent are valid UTF-8, which text in a
/// legacy encoding almost never is: a UTF-8 file where a few games were pasted
/// from another one.
fn is_mostly_utf8(bytes: &[u8]) -> bool {
    let (mut valid, mut invalid) = (0_usize, 0_usize);
    for line in bytes.split_inclusive(|&byte| byte == b'\n') {
        if line.is_ascii() {
            continue;
        }
        if std::str::from_utf8(line).is_ok() {
            valid += 1;
        } else {
            invalid += 1;
        }
    }
    valid > invalid
}

/// The text of a UTF-8 file, its lines that are not UTF-8 decoded from the
/// encoding they seem to share.
fn decode_stray_lines(bytes: &[u8]) -> Vec<u8> {
    let is_stray = |line: &&[u8]| std::str::from_utf8(line).is_err();
    let lines = || bytes.split_inclusive(|&byte| byte == b'\n');
    let stray_lines: Vec<u8> = lines().filter(is_stray).flatten().copied().collect();
    let encoding = detect_legacy_encoding(&stray_lines);

    let mut text = Vec::with_capacity(bytes.len() + stray_lines.len());
    for line in lines() {
        if is_stray(&line) {
            text.extend_from_slice(&decode(encoding, line));
        } else {
            text.extend_from_slice(line);
        }
    }
    text
}

fn detect_legacy_encoding(bytes: &[u8]) -> &'static Encoding {
    let mut detector = EncodingDetector::new(Iso2022JpDetection::Deny);
    let mut sampled = 0;
    for line in bytes.split_inclusive(|&byte| byte == b'\n') {
        if line.is_ascii() {
            continue;
        }
        detector.feed(line, false);
        sampled += line.len();
        if sampled >= DETECTION_SAMPLE_LIMIT {
            break;
        }
    }
    detector.feed(&[], true);
    detector.guess(None, Utf8Detection::Deny)
}

/// Bytes that are invalid in `encoding` become U+FFFD rather than an error.
fn decode<'bytes>(encoding: &'static Encoding, bytes: &'bytes [u8]) -> Cow<'bytes, [u8]> {
    match encoding.decode_without_bom_handling(bytes).0 {
        Cow::Borrowed(text) => Cow::Borrowed(text.as_bytes()),
        Cow::Owned(text) => Cow::Owned(text.into_bytes()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use encoding_rs::{UTF_16LE, WINDOWS_1250, WINDOWS_1251, WINDOWS_1252};

    fn headers(white: &str, black: &str, event: &str) -> String {
        format!(
            "[Event \"{event}\"]\n[White \"{white}\"]\n[Black \"{black}\"]\n[Result \"1-0\"]\n\n1. e4 e5 2. Nf3 1-0\n\n"
        )
    }

    /// Encode `text` in `encoding`, check `to_utf8` detects that encoding and
    /// gives the original text back.
    fn assert_round_trip(text: &str, encoding: &'static Encoding) {
        let (encoded, _, unmappable) = encoding.encode(text);
        assert!(!unmappable, "{text} is not representable in {encoding:?}");
        let (decoded, detected) = to_utf8(&encoded);
        assert_eq!(detected, encoding);
        assert_eq!(std::str::from_utf8(&decoded).unwrap(), text);
    }

    #[test]
    fn utf8_is_borrowed_unchanged() {
        let text = headers("Bacrot, Étienne", "Ding, Liren", "Café Open");
        let (decoded, encoding) = to_utf8(text.as_bytes());
        assert_eq!(encoding, UTF_8);
        assert!(matches!(decoded, Cow::Borrowed(_)));
        assert_eq!(decoded.as_ref(), text.as_bytes());
    }

    /// A UTF-8 collection with a Windows-1252 game appended: its own names stay
    /// as they are, and those of the appended game are read.
    #[test]
    fn stray_legacy_games_of_a_utf8_file_are_decoded_alone() {
        let utf8_games = headers("Đoković, André", "Müller, Jörg", "Meč").repeat(20);
        let stray_game = headers("Bacrot, Étienne", "Lautier, Joël", "Méribel");
        let (stray_bytes, _, _) = WINDOWS_1252.encode(&stray_game);
        let mut bytes = utf8_games.clone().into_bytes();
        bytes.extend_from_slice(&stray_bytes);

        let (decoded, encoding) = to_utf8(&bytes);
        assert_eq!(encoding, UTF_8);
        assert_eq!(std::str::from_utf8(&decoded).unwrap(), utf8_games + &stray_game);
    }

    #[test]
    fn byte_order_marks_are_honoured_and_stripped() {
        let text = headers("Bacrot, Étienne", "Ding, Liren", "Café Open");

        let mut utf8_with_mark = vec![0xEF, 0xBB, 0xBF];
        utf8_with_mark.extend_from_slice(text.as_bytes());
        let (decoded, encoding) = to_utf8(&utf8_with_mark);
        assert_eq!(encoding, UTF_8);
        assert_eq!(decoded.as_ref(), text.as_bytes());

        let mut utf16_with_mark = vec![0xFF, 0xFE];
        for unit in text.encode_utf16() {
            utf16_with_mark.extend_from_slice(&unit.to_le_bytes());
        }
        let (decoded, encoding) = to_utf8(&utf16_with_mark);
        assert_eq!(encoding, UTF_16LE);
        assert_eq!(decoded.as_ref(), text.as_bytes());
    }

    #[test]
    fn western_european_legacy_encoding_is_detected() {
        let text = headers("Bacrot, Étienne", "Lautier, Joël", "Championnat de France, Méribel")
            + &headers(
                "Pomar Salamanca, Arturo",
                "Illescas Córdoba, Miguel",
                "Campeonato de España",
            );
        assert_round_trip(&text, WINDOWS_1252);
    }

    #[test]
    fn central_european_legacy_encoding_is_detected() {
        let text = headers("Świercz, Dariusz", "Wojtaszek, Radosław", "Mistrzostwa Polski, Łódź")
            + &headers("Navara, David", "Laznička, Viktor", "Mistrovství České republiky");
        assert_round_trip(&text, WINDOWS_1250);
    }

    #[test]
    fn detection_finds_rare_accents_deep_in_a_large_file() {
        // 2 MiB of ASCII games, then one game with Windows-1250 names.
        let ascii_game = headers("Fischer, Robert James", "Tal, Mikhail", "Stockholm Interzonal");
        let mut text = ascii_game.repeat(2 * 1024 * 1024 / ascii_game.len());
        text += &headers("Świercz, Dariusz", "Wojtaszek, Radosław", "Mistrzostwa Polski, Łódź");
        assert_round_trip(&text, WINDOWS_1250);
    }

    #[test]
    fn cyrillic_legacy_encoding_is_detected() {
        let text = headers("Карпов, Анатолий", "Каспаров, Гарри", "Чемпионат мира, Москва");
        assert_round_trip(&text, WINDOWS_1251);
    }
}
