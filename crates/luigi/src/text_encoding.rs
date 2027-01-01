//! The encoding of a PGN file: every text is read as UTF-8.
//!
//! PGN files in the wild are often not UTF-8: old collections and many database exports use Latin-1 or Windows-1252, Central-European ones Windows-1250, Russian ones Windows-1251. [`to_utf8`] turns any of them into UTF-8 before it is read:
//!
//! 1. A byte-order mark (UTF-8, UTF-16LE, UTF-16BE) decides the encoding, and so do the zero bytes of UTF-16 without one.
//! 2. Otherwise valid UTF-8, which includes plain ASCII, is used as it is, without copying.
//! 3. Otherwise, a text whose accented lines or characters are mostly UTF-8, or that has the mark of UTF-8, is UTF-8 with stray lines, pasted from another file: what is not UTF-8 in them is decoded alone. Letters of a legacy encoding may be UTF-8 by chance, those of Thai the most, so some stray names stay garbled.
//! 4. Otherwise the legacy encoding is detected with `chardetng`, the detector Firefox uses, and decoded with `encoding_rs`.
//!
//! Only lines holding bytes beyond ASCII tell legacy encodings apart, so the detector sees those alone, up to [`DETECTION_SAMPLE_LIMIT`] bytes: detection stays fast on files of gigabytes whose accented names are rare. One guess decodes the whole file, so a file mixing legacy encodings keeps all its games and moves, but some names are garbled.
//!
//! A guess may be wrong, and a character of two bytes may end with the byte of a bracket or a brace: where the guess leaves more of them unpaired than Windows-1252 does, it is not followed, since a game would be read as part of the one before it ([`decode_lines`]).

use std::borrow::Cow;
use std::collections::BTreeSet;

use chardetng::{EncodingDetector, Iso2022JpDetection, Utf8Detection};
use encoding_rs::{Encoding, UTF_8, UTF_16BE, UTF_16LE, WINDOWS_1252};

use crate::parallel::{self, PART, threads_for};

/// Bytes of lines beyond ASCII fed to the encoding detector, at most: far more than a confident guess needs.
const DETECTION_SAMPLE_LIMIT: usize = 1024 * 1024;

/// Bytes at the start of a file searched for the zeros of UTF-16.
const UTF_16_SAMPLE: usize = 4096;

/// The fewest ASCII characters that make a text UTF-16: a stray zero makes none, and no game is shorter.
const LEAST_UTF_16_PAIRS: usize = 4;

/// The most threads that check a text as UTF-8: past them, the memory gives the bytes no faster.
const CHECKING_THREADS: usize = 8;

/// The fewest characters of UTF-8 that say what a file is against the count of its lines.
const FEWEST_CHARACTERS: usize = 16;

/// The PGN `bytes` as UTF-8, with the encoding they were read as. Valid UTF-8 is borrowed, not copied, without its byte-order mark: a borrowed text is always the end of `bytes`.
pub(crate) fn to_utf8(bytes: &[u8]) -> (Cow<'_, [u8]>, &'static Encoding) {
    let (marked, text) = match Encoding::for_bom(bytes) {
        Some((encoding, length)) => (Some(encoding), bytes.get(length..).unwrap_or_default()),
        None => (utf_16_without_mark(bytes), bytes),
    };
    if let Some(encoding) = marked.filter(|&encoding| encoding != UTF_8) {
        return (decode(encoding, text), encoding);
    }
    if is_utf8(text, PART, threads_for(text.len(), CHECKING_THREADS)) {
        return (Cow::Borrowed(text), UTF_8);
    }
    if marked.is_some() || is_mostly_utf8(text) {
        return (Cow::Owned(decode_stray_lines(text)), UTF_8);
    }
    let encoding = detect_legacy_encoding(lines(text));
    if encoding.is_single_byte() {
        return (decode(encoding, text), encoding);
    }
    (Cow::Owned(decode_lines(encoding, text, decode)), encoding)
}

/// Whether `text` is valid UTF-8, its parts of about `part` bytes, four at least, checked by several threads.
///
/// A part ends where a character starts, so a valid text has valid parts, and valid parts make a valid text.
fn is_utf8(text: &[u8], part: usize, threads: usize) -> bool {
    let mut rest = text;
    let parts = std::iter::from_fn(|| {
        let mut end = part.min(rest.len());
        // No character has more than three bytes after its first: past three, the text is not UTF-8, wherever it is cut.
        for _ in 0..3 {
            if rest.get(end).is_none_or(|byte| byte & 0b1100_0000 != 0b1000_0000) {
                break;
            }
            end -= 1;
        }
        let (first, after) = rest.split_at_checked(end)?;
        rest = after;
        (!first.is_empty()).then_some(first)
    });
    !parallel::any(threads, parts, |part| std::str::from_utf8(part).is_err())
}

/// The byte order of a UTF-16 text without a mark. PGN is ASCII but for names and comments, so in UTF-16 one byte of many pairs is zero, the same one of each; no other encoding of a PGN holds a zero.
fn utf_16_without_mark(bytes: &[u8]) -> Option<&'static Encoding> {
    let sample = bytes.get(..UTF_16_SAMPLE).unwrap_or(bytes);
    let (pairs, _) = sample.as_chunks::<2>();
    let count = |zero: usize| {
        let is_ascii =
            |pair: &&[u8; 2]| pair.get(zero) == Some(&0) && pair.get(1 - zero).is_some_and(|&byte| byte != 0);
        pairs.iter().filter(is_ascii).count()
    };
    let (big, little) = (count(0), count(1));
    let most = big.max(little);
    if most < LEAST_UTF_16_PAIRS || most * 4 <= pairs.len() {
        None
    } else if little > big {
        Some(UTF_16LE)
    } else {
        Some(UTF_16BE)
    }
}

/// The lines of `bytes`, each with the line feed or the carriage return ending it: some files end theirs with a carriage return alone.
fn lines(bytes: &[u8]) -> impl Iterator<Item = &[u8]> {
    bytes.split_inclusive(|byte| matches!(byte, b'\n' | b'\r'))
}

/// Whether most of what is beyond ASCII is valid UTF-8, which text in a legacy encoding almost never is: counted in lines, which a stray game full of accents makes few of, or in characters, for a file of long lines. A few characters may be UTF-8 by chance, so that count needs [`FEWEST_CHARACTERS`] of them and a line that has nothing else.
fn is_mostly_utf8(bytes: &[u8]) -> bool {
    let (mut valid, mut invalid) = (0_usize, 0_usize);
    for line in lines(bytes).filter(|line| !line.is_ascii()) {
        if std::str::from_utf8(line).is_ok() {
            valid += 1;
        } else {
            invalid += 1;
        }
    }
    if valid > invalid || valid == 0 {
        return valid > 0;
    }
    let (characters, strays) = count_utf8(bytes);
    characters >= FEWEST_CHARACTERS && characters > strays
}

/// How many characters of UTF-8 beyond ASCII `bytes` hold, and how many runs of bytes that are none.
fn count_utf8(bytes: &[u8]) -> (usize, usize) {
    let (mut characters, mut strays) = (0, 0);
    for chunk in bytes.utf8_chunks() {
        characters += beyond_ascii(chunk.valid()).count();
        strays += usize::from(!chunk.invalid().is_empty());
    }
    (characters, strays)
}

fn beyond_ascii(text: &str) -> impl Iterator<Item = char> {
    text.chars().filter(|character| !character.is_ascii())
}

/// The scripts of a UTF-8 file, as those of its lines that are wholly UTF-8: a character of another one on a line that is not is two bytes of another encoding.
struct Scripts(BTreeSet<u32>);

impl Scripts {
    fn of(bytes: &[u8]) -> Self {
        let valid = lines(bytes).filter_map(|line| std::str::from_utf8(line).ok());
        Scripts(valid.flat_map(beyond_ascii).map(Self::script).collect())
    }

    /// The block of 128 code points `character` stands in, which tells the alphabets apart; the ideographs and syllables of East Asia, from U+2E80, are one.
    fn script(character: char) -> u32 {
        u32::from(character).min(0x2E80) / 128
    }

    /// Whether a line that is not UTF-8 is so for a few bytes: its characters are of the file's scripts, or punctuation, and as many as the runs of stray bytes.
    fn is_mixed(&self, line: &[u8]) -> bool {
        let (characters, strays) = count_utf8(line);
        let is_known =
            |character| matches!(character, '\u{2000}'..='\u{206F}') || self.0.contains(&Self::script(character));
        characters > 0
            && characters >= strays
            && line
                .utf8_chunks()
                .flat_map(|chunk| beyond_ascii(chunk.valid()))
                .all(is_known)
    }
}

/// The text of a UTF-8 file, what is not UTF-8 decoded from the encoding its stray lines seem to share: a line as a whole, or the stray bytes alone of a line that mixes both.
fn decode_stray_lines(bytes: &[u8]) -> Vec<u8> {
    let scripts = Scripts::of(bytes);
    // The characters of UTF-8 on a mixed line say nothing of the other encoding.
    let strays: Vec<Cow<'_, [u8]>> = lines(bytes)
        .filter(|line| std::str::from_utf8(line).is_err())
        .map(|line| {
            if !scripts.is_mixed(line) {
                return Cow::Borrowed(line);
            }
            let kept = line.utf8_chunks().flat_map(|chunk| {
                let ascii = chunk.valid().bytes().filter(u8::is_ascii);
                ascii.chain(chunk.invalid().iter().copied())
            });
            Cow::Owned(kept.collect())
        })
        .collect();
    let encoding = detect_legacy_encoding(strays.iter().map(AsRef::as_ref));
    drop(strays);
    decode_lines(encoding, bytes, |encoding, line| decode_stray(&scripts, encoding, line))
}

/// A line of a UTF-8 file, decoded from `encoding` where it is stray. An encoding of two bytes that reads the whole line without a fault is that of the line: its characters are often UTF-8 by chance.
fn decode_stray<'bytes>(scripts: &Scripts, encoding: &'static Encoding, line: &'bytes [u8]) -> Cow<'bytes, [u8]> {
    if std::str::from_utf8(line).is_ok() {
        return Cow::Borrowed(line);
    }
    let reads_whole = || {
        !encoding.is_single_byte()
            && encoding
                .decode_without_bom_handling_and_without_replacement(line)
                .is_some()
    };
    if !scripts.is_mixed(line) || reads_whole() {
        return decode(encoding, line);
    }
    let mut text = Vec::with_capacity(line.len());
    for chunk in line.utf8_chunks() {
        text.extend_from_slice(chunk.valid().as_bytes());
        text.extend_from_slice(&decode(encoding, chunk.invalid()));
    }
    Cow::Owned(text)
}

fn detect_legacy_encoding<'bytes>(lines: impl Iterator<Item = &'bytes [u8]>) -> &'static Encoding {
    let mut detector = EncodingDetector::new(Iso2022JpDetection::Deny);
    let mut sampled = 0;
    for line in lines.filter(|line| !line.is_ascii()) {
        detector.feed(line, false);
        sampled += line.len();
        if sampled >= DETECTION_SAMPLE_LIMIT {
            break;
        }
    }
    detector.feed(&[], true);
    detector.guess(None, Utf8Detection::Deny)
}

/// `bytes` decoded from a legacy `encoding` by `decode_line`, line after line. An encoding of two bytes guessed wrong may take the bracket or the brace that closes a tag or a comment for the end of a character. Where one may have been taken, and Windows-1252 leaves fewer of them unpaired, the tag line and the lines up to the next are decoded as Windows-1252 instead, their names garbled and their moves kept.
fn decode_lines(
    encoding: &'static Encoding,
    bytes: &[u8],
    decode_line: impl for<'line> Fn(&'static Encoding, &'line [u8]) -> Cow<'line, [u8]>,
) -> Vec<u8> {
    let mut text = Vec::with_capacity(bytes.len());
    let mut lines = lines(bytes).peekable();
    // What a comment left open may take ends at the next tag line, for the reader too.
    while let Some(first) = lines.next() {
        let block = text.len();
        let mut fallback = Vec::new();
        let mut may_lose = opens_tag(first) && ends_after_character(first.trim_ascii_end(), b']');
        let mut line = first;
        loop {
            text.extend_from_slice(&decode_line(encoding, line));
            if !encoding.is_single_byte() {
                fallback.extend_from_slice(&decode_line(WINDOWS_1252, line));
                may_lose |= may_close_comment(line);
            }
            match lines.next_if(|line| !opens_tag(line)) {
                Some(next) => line = next,
                None => break,
            }
        }
        if may_lose && unpaired(text.get(block..).unwrap_or_default()) > unpaired(&fallback) {
            text.truncate(block);
            text.append(&mut fallback);
        }
    }
    text
}

/// Whether a line holds a `}` after a byte beyond ASCII, which may be one character with it, and before a blank, a parenthesis or the line's end, as the one closing a comment stands. In a word of an encoding of two bytes, another character follows.
fn may_close_comment(line: &[u8]) -> bool {
    line.split_inclusive(|&byte| byte == b'}')
        .scan(0, |end, piece| {
            *end += piece.len();
            let next = line.get(*end);
            Some(
                ends_after_character(piece, b'}')
                    && next.is_none_or(|byte| byte.is_ascii_whitespace() || matches!(byte, b'(' | b')')),
            )
        })
        .any(|may_close| may_close)
}

/// Whether `bytes` end with `closing` after a byte beyond ASCII.
fn ends_after_character(bytes: &[u8], closing: u8) -> bool {
    matches!(bytes, [.., before, last] if *last == closing && !before.is_ascii())
}

/// Whether a line opens a tag pair.
fn opens_tag(line: &[u8]) -> bool {
    let name = line.trim_ascii_start().strip_prefix(b"[").map(<[u8]>::trim_ascii_start);
    name.is_some_and(|name| name.first().is_some_and(u8::is_ascii_alphabetic))
}

/// How many brackets and braces of a tag line and its movetext do not pair up: a `{` in a comment or a `}` out of one, a comment left open, a first line that opens a tag and does not end with its `]`.
fn unpaired(block: &[u8]) -> usize {
    let first = lines(block).next().unwrap_or_default();
    let mut count = usize::from(opens_tag(first) && !first.trim_ascii_end().ends_with(b"]"));
    let mut in_comment = false;
    for byte in block {
        match byte {
            b'{' => {
                count += usize::from(in_comment);
                in_comment = true;
            }
            b'}' => {
                count += usize::from(!in_comment);
                in_comment = false;
            }
            _ => {}
        }
    }
    count + usize::from(in_comment)
}

/// `bytes` decoded from `encoding`, those invalid in it becoming U+FFFD rather than an error.
fn decode<'bytes>(encoding: &'static Encoding, bytes: &'bytes [u8]) -> Cow<'bytes, [u8]> {
    match encoding.decode_without_bom_handling(bytes).0 {
        Cow::Borrowed(text) => Cow::Borrowed(text.as_bytes()),
        Cow::Owned(text) => Cow::Owned(text.into_bytes()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use encoding_rs::{BIG5, EUC_KR, GBK, SHIFT_JIS, UTF_16LE, WINDOWS_874, WINDOWS_1250, WINDOWS_1251, WINDOWS_1252};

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

    /// The brackets and braces of `bytes`, in their order.
    fn brackets(bytes: &[u8]) -> Vec<u8> {
        let brackets = bytes.iter().filter(|byte| matches!(byte, b'[' | b']' | b'{' | b'}'));
        brackets.copied().collect()
    }

    /// The bytes of `text` in `encoding`.
    fn encoded(text: &str, encoding: &'static Encoding) -> Vec<u8> {
        let (bytes, _, unmappable) = encoding.encode(text);
        assert!(!unmappable, "{text} is not representable in {encoding:?}");
        bytes.into_owned()
    }

    fn decoded(bytes: &[u8]) -> String {
        String::from_utf8(to_utf8(bytes).0.into_owned()).unwrap()
    }

    /// A byte-order mark says the file is UTF-8, not that every line of it is.
    #[test]
    fn stray_lines_after_a_utf8_mark_are_decoded() {
        let stray = headers("Bacrot, Étienne", "Lautier, Joël", "Méribel");
        let mut bytes = vec![0xEF, 0xBB, 0xBF];
        bytes.extend(encoded(&stray, WINDOWS_1252));
        assert_eq!(decoded(&bytes), stray);
    }

    #[test]
    fn utf16_without_a_mark_is_found() {
        let text = headers("Карпов, Анатолий", "Bacrot, Étienne", "Café Open");
        let little: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let big: Vec<u8> = text.encode_utf16().flat_map(u16::to_be_bytes).collect();
        for bytes in [&little, &big] {
            assert_eq!(decoded(bytes), text);
        }
        assert_eq!(decoded(b""), "");
        assert_eq!(decoded(b"*"), "*");
    }

    /// Lines ended by a carriage return alone are lines: a stray name spoils its own, and no other.
    #[test]
    fn a_stray_line_of_a_file_with_bare_carriage_returns_is_decoded_alone() {
        let utf8 = headers("Đoković, André", "Müller, Jörg", "Meč").replace('\n', "\r");
        let stray = headers("Bacrot, Étienne", "Lautier, Joël", "Méribel").replace('\n', "\r");
        let mut bytes = utf8.repeat(5).into_bytes();
        bytes.extend(encoded(&stray, WINDOWS_1252));
        assert_eq!(decoded(&bytes), utf8.repeat(5) + &stray);
    }

    /// A line holding both keeps its UTF-8 characters: only the bytes that are not UTF-8 are decoded.
    #[test]
    fn a_stray_byte_leaves_the_utf8_of_its_line_alone() {
        let utf8 = headers("Đoković, André", "Müller, Jörg", "Open");
        let mut bytes = utf8.clone().into_bytes();
        bytes.extend("[White \"Meč’, Andr".as_bytes());
        bytes.extend(b"\xE9\"]\n\n1. e4 *\n");
        assert_eq!(decoded(&bytes), utf8 + "[White \"Meč’, André\"]\n\n1. e4 *\n");
    }

    /// One long line of UTF-8 weighs its characters, not one line, against the stray lines after it.
    #[test]
    fn a_file_is_utf8_by_its_characters_not_its_lines() {
        let long = format!("[Event \"{}\"]\n", "Đoković Müller ".repeat(20));
        let mut bytes = long.clone().into_bytes();
        bytes.extend(b"[White \"Andr\xE9\"]\n[Black \"Jos\xE9\"]\n");
        assert_eq!(decoded(&bytes), long + "[White \"André\"]\n[Black \"José\"]\n");
    }

    /// The second byte of a character of two bytes may be that of a bracket or a brace: a wrong guess never takes the one that closes a tag or a comment, which would join it to the games after it.
    #[test]
    fn no_closing_bracket_or_brace_is_lost_to_a_character_of_two_bytes() {
        for encoding in [SHIFT_JIS, GBK, BIG5, EUC_KR] {
            for lead in 0x81..=0xFE {
                for (before, after) in [
                    ("1. e4 {", "} e5 {b} *\n"),
                    ("1. e4 {a\nb", "}\ne5 *\n"),
                    ("[White \"a", "]\n\n1. e4 *\n"),
                ] {
                    let game = [before.as_bytes(), &[lead], after.as_bytes()].concat();
                    let text = decode_lines(encoding, &game, decode);
                    assert_eq!(brackets(&text), brackets(&game), "{encoding:?} {}", game.escape_ascii());
                }
            }
        }
    }

    /// The characters of `Shift_JIS` and Big5 that end with the byte of a bracket or a brace are read as they are, wherever comments stand.
    #[test]
    fn comments_in_an_encoding_of_two_bytes_are_read() {
        let game = |movetext: &str| headers("羽生, 善治", "渡辺, 明", "日本選手権") + movetext + "\n\n";
        let japanese = [
            "1. e4 {この手はマッチで 1-0 と\nなった} e5 2. Nf3 1-0",
            "1. e4 {マスター} e5 {ドイツ} *",
            "1. e4 {[%clk 0:01] マスター} e5 {ボ} *",
            "1. e4 {ソ連} e5 {[%clk 0:01]} (1... c5 {ゾ}) *",
        ];
        let text: String = japanese.into_iter().map(game).collect();
        assert_eq!(decoded(&encoded(&text, SHIFT_JIS)), text);

        let mut mixed = headers("Müller, Jörg", "Đoković", "Méribel").repeat(20);
        let strays = encoded(&text, SHIFT_JIS);
        let bytes = [mixed.as_bytes(), &strays].concat();
        mixed.push_str(&text);
        assert_eq!(decoded(&bytes), mixed);

        let chinese =
            headers("許銀川", "陳啟明", "加州公開賽") + "1. e4 {加州, 包} e5 {因為\n破財} 2. Nf3 {[%clk 0:01] 徐} *\n";
        let chinese = chinese.repeat(3);
        assert_eq!(decoded(&encoded(&chinese, BIG5)), chinese);
    }

    /// A stray game may hold more characters beyond ASCII than all the UTF-8 games before it.
    #[test]
    fn a_stray_game_of_many_characters_leaves_the_utf8_games_alone() {
        let utf8 = headers("Müller, Jörg", "Smith", "Open").repeat(20);
        for (stray, encoding) in [
            (
                headers("Карпов, Анатолий", "Каспаров, Гарри", "Чемпионат мира, Москва"),
                WINDOWS_1251,
            ),
            (headers("谢军", "侯逸凡", "全国象棋个人赛"), GBK),
        ] {
            let bytes = [utf8.as_bytes(), &encoded(&stray, encoding)].concat();
            assert_eq!(decoded(&bytes), utf8.clone() + &stray);
        }
    }

    #[test]
    fn a_stray_zero_does_not_make_a_text_utf16() {
        for text in ["e4*\0", "1. e4 *\0", "\0\0\0\0"] {
            assert_eq!(decoded(text.as_bytes()), text);
        }
    }

    #[test]
    fn a_file_in_shift_jis_is_read() {
        let text = headers("羽生, 善治", "渡辺, 明", "日本選手権").repeat(3) + "1. e4 {日本} e5 *\n";
        assert_eq!(decoded(&encoded(&text, SHIFT_JIS)), text);
    }

    /// A comment that is open in the file stays open: the byte of a brace that ends one of its characters does not close it, which would make moves of what follows.
    #[test]
    fn a_comment_left_open_in_shift_jis_stays_open() {
        let games = headers("羽生, 善治", "渡辺, 明", "日本選手権").repeat(3);
        for damaged in [
            "[Event \"選手権\"]\n\n1. e4 e5 {この手はマッチで 1-0 のとき 2. d4 が",
            "[Event \"選手権\"]\n\n1. e4 {トーマス 2. d4 d5\n\n[Event \"日本\"]\n\n1. c4 *\n",
        ] {
            let text = games.clone() + damaged;
            assert_eq!(decoded(&encoded(&text, SHIFT_JIS)), text);
        }
    }

    /// Two bytes of another encoding may be a character of UTF-8 by chance, as often as not on a short line.
    #[test]
    fn stray_lines_with_characters_of_utf8_by_chance_are_decoded_whole() {
        let utf8 = headers("Müller, Jörg", "Đoković", "Open").repeat(20);
        for (stray, encoding) in [
            (headers("김지석", "챔피언", "한국 선수권 대회"), EUC_KR),
            (headers("谢军", "全国, 卢", "全国象棋个人赛"), GBK),
            (headers("สมชาย", "วิชัย", "การแข่งขันหมากรุกชิงแชมป์ประเทศไทย"), WINDOWS_874),
        ] {
            let bytes = [utf8.as_bytes(), &encoded(&stray, encoding)].concat();
            assert_eq!(decoded(&bytes), utf8.clone() + &stray);
        }
    }

    /// A few characters of UTF-8 by chance do not make a legacy file UTF-8.
    #[test]
    fn a_short_legacy_file_is_not_taken_for_utf8() {
        let text =
            "[Event \"谢 莫 錯\"]\n[White \"錯\"]\n[Site \"x\"]\n\n1. e4 {莫} e5 2. Nf3 Nc6 {谢军 1-0 陆 卢 卢} *\n";
        assert_eq!(decoded(&encoded(text, GBK)), text);
    }

    /// Characters of one to four bytes, whole, then with each byte taken out or replaced: the answer is the one of the standard library, wherever the text is cut.
    #[test]
    fn a_text_checked_in_parts_is_utf_8_when_it_is_whole() {
        let whole = "aé€😀b€€é😀😀 née, Ñ".as_bytes();
        let mut texts = vec![whole.to_vec(), Vec::new(), vec![0x80; 20], vec![b'a'; 20]];
        for place in 0..whole.len() {
            let mut shorter = whole.to_vec();
            shorter.remove(place);
            texts.push(shorter);
            for byte in [b'a', 0x80, 0xE9, 0xF0, 0xFF] {
                let mut replaced = whole.to_vec();
                replaced[place] = byte;
                texts.push(replaced);
            }
        }
        for text in texts {
            for part in 4..=12 {
                for threads in [1, 3] {
                    assert_eq!(
                        is_utf8(&text, part, threads),
                        std::str::from_utf8(&text).is_ok(),
                        "parts of {part}: {}",
                        text.escape_ascii()
                    );
                }
            }
        }
    }
}
