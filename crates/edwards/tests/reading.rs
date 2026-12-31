//! The reader against hand-written fixtures, each game's events in order as the PGN standard defines them: tags (section 8.1), comments (section 5), the escape mechanism (section 6), variations (section 8.2.5) and results (section 8.2.6).

use core::fmt::{self, Debug, Formatter};

use edwards::{Control, GameResult, Nag, PgnError, PgnErrorKind, Reader, Visitor};
use lucena::{San, SanSyntaxError};

/// Bytes of the input, shown as escaped ASCII when a test fails.
#[derive(Clone, PartialEq, Eq)]
struct Text(Vec<u8>);

impl Debug for Text {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "\"{}\"", self.0.escape_ascii())
    }
}

/// One call the reader made to the visitor.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Event {
    BeginTags,
    Tag(Text, Text),
    BeginMovetext,
    Comment(Text),
    San(String, Text),
    Nag(u8),
    BeginVariation,
    EndVariation,
    Result(GameResult),
    Error(PgnErrorKind, usize),
    EndGame,
}

use Event::{BeginMovetext, BeginTags, BeginVariation, EndGame, EndVariation};

fn tag(name: &str, value: &str) -> Event {
    Event::Tag(Text(name.as_bytes().to_vec()), Text(value.as_bytes().to_vec()))
}

fn error(kind: PgnErrorKind, offset: usize) -> Event {
    Event::Error(kind, offset)
}

fn comment(text: &str) -> Event {
    Event::Comment(Text(text.as_bytes().to_vec()))
}

fn result(result: GameResult) -> Event {
    Event::Result(result)
}

/// A move, as the standard writes it, and the bytes it was read from.
fn san(written: &str, token: &str) -> Event {
    Event::San(written.to_owned(), Text(token.as_bytes().to_vec()))
}

/// A visitor recording every event, the moves only when `moves` is set, answering each with `control`.
struct Recorder {
    events: Vec<Event>,
    control: fn(&Event) -> Control,
    moves: bool,
}

impl Recorder {
    fn record(&mut self, event: Event) -> Control {
        let control = (self.control)(&event);
        self.events.push(event);
        control
    }
}

impl<'input> Visitor<'input> for Recorder {
    type Output = Vec<Event>;

    fn begin_tags(&mut self) -> Control {
        self.record(BeginTags)
    }

    fn tag(&mut self, name: &'input [u8], value: &'input [u8]) -> Control {
        self.record(Event::Tag(Text(name.to_vec()), Text(value.to_vec())))
    }

    fn begin_movetext(&mut self) -> Control {
        self.record(BeginMovetext)
    }

    fn comment(&mut self, comment: &'input [u8]) -> Control {
        self.record(Event::Comment(Text(comment.to_vec())))
    }

    fn san(&mut self, san: San, token: &'input [u8]) -> Control {
        if self.moves {
            self.record(Event::San(san.to_string(), Text(token.to_vec())))
        } else {
            Control::Continue
        }
    }

    fn nag(&mut self, nag: Nag) -> Control {
        self.record(Event::Nag(nag.value()))
    }

    fn begin_variation(&mut self) -> Control {
        self.record(BeginVariation)
    }

    fn end_variation(&mut self) -> Control {
        self.record(EndVariation)
    }

    fn result(&mut self, result: GameResult) -> Control {
        self.record(Event::Result(result))
    }

    fn error(&mut self, error: PgnError) -> Control {
        self.record(Event::Error(error.kind(), error.offset()))
    }

    fn end_game(&mut self) -> Vec<Event> {
        self.events.push(EndGame);
        core::mem::take(&mut self.events)
    }
}

/// Every game of `input`, each visitor method answered by `control`, the moves recorded when `moves` is set.
fn record(input: &[u8], control: fn(&Event) -> Control, moves: bool) -> Vec<Vec<Event>> {
    let mut reader = Reader::new(input);
    let mut recorder = Recorder {
        events: Vec::new(),
        control,
        moves,
    };
    let mut games = Vec::new();
    while let Some(game) = reader.read_game(&mut recorder) {
        games.push(game);
    }
    games
}

/// Every game of `input`, each visitor method answered by `control`, the moves left out.
fn games_with(input: &[u8], control: fn(&Event) -> Control) -> Vec<Vec<Event>> {
    record(input, control, false)
}

fn games(input: &[u8]) -> Vec<Vec<Event>> {
    games_with(input, |_| Control::Continue)
}

/// Every game of `input`, its moves included.
fn games_with_moves(input: &[u8]) -> Vec<Vec<Event>> {
    record(input, |_| Control::Continue, true)
}

/// Section 8.1: the tag pairs of the standard's example game, an escaped quote and backslash left as written (section 7), an empty value, and spaces inside the brackets or none between the name and the value.
#[test]
fn tags_are_read_as_their_name_and_raw_value() {
    let expected = vec![
        BeginTags,
        tag("Event", "F/S Return Match"),
        tag("Site", "Belgrade, Serbia JUG"),
        tag("Date", "1992.11.04"),
        tag("Round", "29"),
        tag("White", "Fischer, Robert J."),
        tag("Black", "Spassky, Boris V."),
        tag("Result", "1/2-1/2"),
        tag("Annotator", r#"A \"quoted\" name, a backslash \\ too"#),
        tag("Empty", ""),
        tag("Spaced", "value"),
        tag("Joined", "value"),
        BeginMovetext,
        result(GameResult::Draw),
        EndGame,
    ];
    assert_eq!(games(include_bytes!("fixtures/tags.pgn")), vec![expected]);
}

/// Section 8.2.6: the four game termination markers, each ending its game.
#[test]
fn each_result_ends_its_game() {
    let game = |event: &str, outcome: GameResult| {
        vec![BeginTags, tag("Event", event), BeginMovetext, result(outcome), EndGame]
    };
    assert_eq!(
        games(include_bytes!("fixtures/results.pgn")),
        vec![
            game("A", GameResult::WhiteWins),
            game("B", GameResult::BlackWins),
            game("C", GameResult::Draw),
            game("D", GameResult::Unknown),
        ]
    );
}

/// Section 8.2.6: a movetext ends at its termination marker, not at a blank line, whether after the comment of a game with no move or between two moves: the result is the game's, and starts no game of its own.
#[test]
fn a_blank_line_in_the_movetext_ends_no_game() {
    let input = b"[Event \"A\"]\n\n{Forfeited, the player\nlate}\n\n0-1\n\n[Event \"B\"]\n\n1. e4 {A comment}\n\n1... e5\n\n2. Nf3 1-0\n";
    assert_eq!(
        games_with_moves(input),
        vec![
            vec![
                BeginTags,
                tag("Event", "A"),
                BeginMovetext,
                comment("Forfeited, the player\nlate"),
                result(GameResult::BlackWins),
                EndGame,
            ],
            vec![
                BeginTags,
                tag("Event", "B"),
                BeginMovetext,
                san("e4", "e4"),
                comment("A comment"),
                san("e5", "e5"),
                san("Nf3", "Nf3"),
                result(GameResult::WhiteWins),
                EndGame,
            ],
        ]
    );
}

/// A game without its result ends where the next tag section starts, or at the end of the input.
#[test]
fn a_game_missing_its_result_ends_at_the_next_tags_or_the_end() {
    assert_eq!(
        games(include_bytes!("fixtures/missing-result.pgn")),
        vec![
            vec![BeginTags, tag("Event", "A"), BeginMovetext, EndGame],
            vec![
                BeginTags,
                tag("Event", "B"),
                BeginMovetext,
                result(GameResult::Unknown),
                EndGame
            ],
            vec![BeginTags, tag("Event", "C"), BeginMovetext, EndGame],
        ]
    );
}

/// Games need no blank line between them, nor a line of their own.
#[test]
fn games_with_no_blank_line_between_them_are_told_apart() {
    assert_eq!(
        games(include_bytes!("fixtures/adjacent-games.pgn")),
        vec![
            vec![
                BeginTags,
                tag("Event", "A"),
                BeginMovetext,
                result(GameResult::WhiteWins),
                EndGame
            ],
            vec![
                BeginTags,
                tag("Event", "B"),
                BeginMovetext,
                result(GameResult::BlackWins),
                EndGame
            ],
            vec![
                BeginTags,
                tag("Event", "C"),
                BeginMovetext,
                result(GameResult::Unknown),
                EndGame
            ],
        ]
    );
}

/// A game with no tag section still begins and ends its tags.
#[test]
fn a_game_without_tags_has_an_empty_tag_section() {
    assert_eq!(
        games(include_bytes!("fixtures/no-tags.pgn")),
        vec![vec![BeginTags, BeginMovetext, result(GameResult::Unknown), EndGame]]
    );
}

/// A byte-order mark at the start of the input is no part of the first game.
#[test]
fn a_byte_order_mark_is_skipped() {
    assert_eq!(
        games(include_bytes!("fixtures/byte-order-mark.pgn")),
        vec![vec![
            BeginTags,
            tag("Event", "A"),
            BeginMovetext,
            result(GameResult::Unknown),
            EndGame
        ]]
    );
}

/// A byte-order mark at the start of a later line, as when files are joined end to end, is skipped like the first.
#[test]
fn a_byte_order_mark_starting_a_later_line_is_skipped() {
    assert_eq!(
        games(b"1-0\n\n\xEF\xBB\xBF[Event \"b\"]\n1. d4 *"),
        vec![
            vec![BeginTags, BeginMovetext, result(GameResult::WhiteWins), EndGame],
            vec![
                BeginTags,
                tag("Event", "b"),
                BeginMovetext,
                result(GameResult::Unknown),
                EndGame
            ],
        ]
    );
}

/// Stray text after a tag on its line, a tag pair opening the next line, is a malformed tag at it, skipped to the line's end: the tag section goes on.
#[test]
fn stray_text_after_a_tag_is_skipped_when_tags_follow() {
    for (input, offset) in [
        (&b"[Event \"a\"]]\n[Site \"b\"]\n\n1. e4 *"[..], 11),
        (b"[Event \"a\"] junk\n[Site \"b\"]\n\n1. e4 *", 12),
        (b"[Event \"a\"] 2nd edition\n[Site \"b\"]\n\n1. e4 *", 12),
        (b"[Event \"a\"] .x\n[Site \"b\"]\n\n1. e4 *", 12),
    ] {
        assert_eq!(
            games(input),
            vec![vec![
                BeginTags,
                tag("Event", "a"),
                error(PgnErrorKind::MalformedTag, offset),
                tag("Site", "b"),
                BeginMovetext,
                result(GameResult::Unknown),
                EndGame,
            ]]
        );
    }
}

/// A comment between a tag and the stray text after it on its line changes nothing: the comment is the tag section's, the stray text a fault, and the tags after it stay in the game.
#[test]
fn stray_text_after_a_comment_after_a_tag_is_skipped_when_tags_follow() {
    assert_eq!(
        games(b"[Event \"a\"] {note} junk\n[Site \"b\"]\n\n1. e4 *"),
        vec![vec![
            BeginTags,
            tag("Event", "a"),
            comment("note"),
            error(PgnErrorKind::MalformedTag, 19),
            tag("Site", "b"),
            BeginMovetext,
            result(GameResult::Unknown),
            EndGame,
        ]]
    );
}

/// Stray text after a tag ends at the next comment or tag pair on its line, which are read as anywhere else: its words, however many, are one fault, and a `[` opening no tag is part of it.
#[test]
fn the_rest_of_a_stray_line_is_read() {
    assert_eq!(
        games(b"[Event \"a\"] junk [Site \"b\"]\n[Date \"c\"]\n\n1. e4 *"),
        vec![vec![
            BeginTags,
            tag("Event", "a"),
            error(PgnErrorKind::MalformedTag, 12),
            tag("Site", "b"),
            tag("Date", "c"),
            BeginMovetext,
            result(GameResult::Unknown),
            EndGame,
        ]]
    );
    assert_eq!(
        games(b"[Event \"a\"] {c} two words {d} ; e\n[Site \"b\"]\n\n1. e4 *"),
        vec![vec![
            BeginTags,
            tag("Event", "a"),
            comment("c"),
            error(PgnErrorKind::MalformedTag, 16),
            comment("d"),
            comment(" e"),
            tag("Site", "b"),
            BeginMovetext,
            result(GameResult::Unknown),
            EndGame,
        ]]
    );
    assert_eq!(
        games(b"[Event \"a\"] junk [%clk 1:00] more\n[Site \"b\"]\n\n1. e4 *"),
        vec![vec![
            BeginTags,
            tag("Event", "a"),
            error(PgnErrorKind::MalformedTag, 12),
            tag("Site", "b"),
            BeginMovetext,
            result(GameResult::Unknown),
            EndGame,
        ]]
    );
}

/// No byte, or nothing but whitespace, holds no game.
#[test]
fn empty_input_holds_no_game() {
    assert_eq!(games(b""), Vec::<Vec<Event>>::new());
    assert_eq!(games(b" \t\r\n\n"), Vec::<Vec<Event>>::new());
    assert_eq!(games(&[0xEF, 0xBB, 0xBF]), Vec::<Vec<Event>>::new());
}

/// Bytes that are not UTF-8 are handed out as they are in a tag value; in the movetext, a word of them is no SAN, with no square where its destination goes.
#[test]
fn tag_values_are_bytes_never_checked_as_utf8() {
    let expected = vec![
        BeginTags,
        Event::Tag(Text(b"Event".to_vec()), Text(vec![0xFF, 0xFE])),
        BeginMovetext,
        error(PgnErrorKind::InvalidSan(SanSyntaxError::Destination), 20),
        result(GameResult::Unknown),
        EndGame,
    ];
    assert_eq!(games(b"[Event \"\xFF\xFE\"]\n\n1. e4 \xFF *\n"), vec![expected]);
}

/// A tag with no name, no value or no closing bracket: an error at its `[`, reading resuming after the next `]`, at a tag pair opening before it on the line, or at the line's end.
#[test]
fn a_malformed_tag_is_an_error_at_its_bracket() {
    let expected = vec![
        BeginTags,
        tag("Event", "A"),
        error(PgnErrorKind::MalformedTag, 12),
        error(PgnErrorKind::MalformedTag, 19),
        error(PgnErrorKind::MalformedTag, 32),
        tag("Round", "1"),
        BeginMovetext,
        result(GameResult::Unknown),
        EndGame,
    ];
    assert_eq!(
        games(include_bytes!("fixtures/errors/malformed-tag.pgn")),
        vec![expected]
    );
}

/// A malformed tag ends at a tag pair opening on its line, which is read: a tag with no quoted value or no name loses no tag after it.
#[test]
fn a_malformed_tag_ends_at_a_tag_pair_on_its_line() {
    for (input, site) in [
        (&b"[Event junk [Site \"b\"]\n\n1. e4 *"[..], 12),
        (b"[ [Site \"b\"]\n\n1. e4 *", 2),
        (b"[Event] [Site \"b\"]\n\n1. e4 *", 8),
    ] {
        assert_eq!(
            games(input),
            vec![vec![
                BeginTags,
                error(PgnErrorKind::MalformedTag, 0),
                tag("Site", "b"),
                BeginMovetext,
                result(GameResult::Unknown),
                EndGame,
            ]],
            "{} (Site at {site})",
            input.escape_ascii()
        );
    }
}

/// A tag value whose line or input ends before its closing quote: an error at its opening quote (section 7: a string holds no newline).
#[test]
fn an_unterminated_tag_value_is_an_error_at_its_quote() {
    let expected = vec![
        BeginTags,
        error(PgnErrorKind::UnterminatedTagValue, 7),
        tag("Site", "B"),
        BeginMovetext,
        result(GameResult::Unknown),
        EndGame,
    ];
    assert_eq!(
        games(include_bytes!("fixtures/errors/unterminated-tag-value.pgn")),
        vec![expected]
    );
    assert_eq!(
        games(b"[Event \"A"),
        vec![vec![
            BeginTags,
            error(PgnErrorKind::UnterminatedTagValue, 7),
            BeginMovetext,
            EndGame
        ]]
    );
}

/// `Stop` ends the game at once, its rest read without events; `Skip` from `error` skips the rest of the game.
#[test]
fn stop_and_skip_after_an_error_end_the_game() {
    let stop_at_tags = games_with(include_bytes!("fixtures/results.pgn"), |event| {
        if *event == BeginTags {
            Control::Stop
        } else {
            Control::Continue
        }
    });
    assert_eq!(stop_at_tags, vec![vec![BeginTags, EndGame]; 4]);
    let skip_after_error = games_with(include_bytes!("fixtures/errors/malformed-tag.pgn"), |event| {
        if matches!(event, Event::Error(..)) {
            Control::Skip
        } else {
            Control::Continue
        }
    });
    assert_eq!(
        skip_after_error,
        vec![vec![
            BeginTags,
            tag("Event", "A"),
            error(PgnErrorKind::MalformedTag, 12),
            EndGame
        ]]
    );
}

/// Section 5: brace comments, which may span lines and hold a semicolon, and line comments, which may hold braces; section 6: a `%` in the first column escapes its line, wherever it is.
#[test]
fn comments_are_raw_and_escaped_lines_are_skipped() {
    let expected = vec![
        BeginTags,
        tag("Event", "A"),
        tag("Site", "B"),
        BeginMovetext,
        comment("A comment before the first move"),
        comment("After e4"),
        comment(" to the end of the line"),
        comment("A comment\nover two lines"),
        comment("{ braces in a line comment }"),
        comment(";not a line comment"),
        comment(""),
        result(GameResult::WhiteWins),
        EndGame,
    ];
    assert_eq!(games(include_bytes!("fixtures/comments.pgn")), vec![expected]);
}

/// A line comment ends before the line feed and a carriage return before it, or at the end of the input.
#[test]
fn a_line_comment_leaves_out_its_line_end() {
    assert_eq!(
        games(b"1. e4 ; crlf\r\n; last"),
        vec![vec![
            BeginTags,
            BeginMovetext,
            comment(" crlf"),
            comment(" last"),
            EndGame
        ]]
    );
}

/// Escaped lines alone hold no game, even after a byte-order mark; a `%` elsewhere than the first column escapes nothing: it is a word of the movetext, and no SAN.
#[test]
fn escaped_lines_alone_hold_no_game() {
    assert_eq!(games(b"% only\n% lines\n"), Vec::<Vec<Event>>::new());
    assert_eq!(games(b"\xEF\xBB\xBF% escaped\n"), Vec::<Vec<Event>>::new());
    assert_eq!(
        games(b" % e4 {seen}"),
        vec![vec![
            BeginTags,
            BeginMovetext,
            error(PgnErrorKind::InvalidSan(SanSyntaxError::Destination), 1),
            comment("seen"),
            EndGame
        ]]
    );
}

/// A brace comment the input ends in: an error at its `{`, which ends the game with the input.
#[test]
fn an_unterminated_comment_is_an_error_at_its_brace() {
    let expected = vec![
        BeginTags,
        tag("Event", "A"),
        BeginMovetext,
        error(PgnErrorKind::UnterminatedComment, 19),
        EndGame,
    ];
    assert_eq!(
        games(include_bytes!("fixtures/errors/unterminated-comment.pgn")),
        vec![expected]
    );
}

/// A comment of a megabyte is handed out whole, as one slice of the input.
#[test]
fn a_comment_of_a_megabyte_is_one_slice() {
    let mut input = b"{".to_vec();
    input.extend(core::iter::repeat_n(b'x', 1 << 20));
    input.extend(b"} *");
    let games = games(&input);
    let [game] = games.as_slice() else {
        panic!("one game expected")
    };
    assert!(matches!(&game[2], Event::Comment(Text(text)) if text.len() == 1 << 20));
    assert_eq!(game[3], result(GameResult::Unknown));
}

/// Section 8.2.5: variations nest, each begun and ended, a comment inside one reported in its place.
#[test]
fn nested_variations_are_begun_and_ended() {
    let expected = vec![
        BeginTags,
        tag("Event", "A"),
        BeginMovetext,
        BeginVariation,
        BeginVariation,
        EndVariation,
        EndVariation,
        BeginVariation,
        comment("Sicilian"),
        EndVariation,
        result(GameResult::WhiteWins),
        EndGame,
    ];
    assert_eq!(games(include_bytes!("fixtures/variations.pgn")), vec![expected]);
}

/// A `)` with no variation open: an error at it, the game going on.
#[test]
fn a_closing_parenthesis_with_no_variation_open_is_an_error() {
    let expected = vec![
        BeginTags,
        tag("Event", "A"),
        BeginMovetext,
        error(PgnErrorKind::UnmatchedClosingParenthesis, 19),
        result(GameResult::Unknown),
        EndGame,
    ];
    assert_eq!(
        games(include_bytes!("fixtures/errors/unmatched-closing-parenthesis.pgn")),
        vec![expected]
    );
}

/// A game ending with a variation open: an error at the outermost `(` left open, then the next game.
#[test]
fn a_variation_left_open_is_an_error_at_its_parenthesis() {
    assert_eq!(
        games(include_bytes!("fixtures/errors/unclosed-variation.pgn")),
        vec![
            vec![
                BeginTags,
                tag("Event", "A"),
                BeginMovetext,
                BeginVariation,
                BeginVariation,
                EndVariation,
                error(PgnErrorKind::UnclosedVariation, 19),
                EndGame,
            ],
            vec![
                BeginTags,
                tag("Event", "B"),
                BeginMovetext,
                result(GameResult::Unknown),
                EndGame
            ],
        ]
    );
}

/// A result inside a variation: an error at it, which ends neither the variation nor the game.
#[test]
fn a_result_inside_a_variation_is_an_error() {
    let expected = vec![
        BeginTags,
        tag("Event", "A"),
        BeginMovetext,
        BeginVariation,
        error(PgnErrorKind::ResultInVariation, 26),
        EndVariation,
        result(GameResult::Unknown),
        EndGame,
    ];
    assert_eq!(
        games(include_bytes!("fixtures/errors/result-in-variation.pgn")),
        vec![expected]
    );
}

/// `Skip` from `begin_variation` skips the variation to its closing parenthesis, which is not reported, nor anything inside, a result included.
#[test]
fn skip_from_a_variation_skips_it_to_its_end() {
    let skip_variations: fn(&Event) -> Control = |event| {
        if *event == BeginVariation {
            Control::Skip
        } else {
            Control::Continue
        }
    };
    assert_eq!(
        games_with(include_bytes!("fixtures/variations.pgn"), skip_variations),
        vec![vec![
            BeginTags,
            tag("Event", "A"),
            BeginMovetext,
            BeginVariation,
            BeginVariation,
            result(GameResult::WhiteWins),
            EndGame,
        ]]
    );
    assert_eq!(
        games_with(
            include_bytes!("fixtures/errors/result-in-variation.pgn"),
            skip_variations
        ),
        vec![vec![
            BeginTags,
            tag("Event", "A"),
            BeginMovetext,
            BeginVariation,
            result(GameResult::Unknown),
            EndGame
        ]]
    );
    assert_eq!(
        games_with(
            include_bytes!("fixtures/errors/unclosed-variation.pgn"),
            skip_variations
        )[0],
        vec![
            BeginTags,
            tag("Event", "A"),
            BeginMovetext,
            BeginVariation,
            error(PgnErrorKind::UnclosedVariation, 19),
            EndGame,
        ]
    );
}

/// `Skip` from `begin_movetext` skips the movetext, its result included.
#[test]
fn skip_from_the_movetext_skips_it_with_its_result() {
    let skip_movetext = games_with(include_bytes!("fixtures/results.pgn"), |event| {
        if *event == BeginMovetext {
            Control::Skip
        } else {
            Control::Continue
        }
    });
    let game = |event: &str| vec![BeginTags, tag("Event", event), BeginMovetext, EndGame];
    assert_eq!(skip_movetext, vec![game("A"), game("B"), game("C"), game("D")]);
}

/// A skipped movetext ends at its game's result or at the next game's tags, and at nothing that only looks like either: a result in a comment, a variation, an escaped line or another word, or a stray `[`.
#[test]
fn a_skipped_movetext_ends_with_its_game() {
    let movetexts: [&[u8]; 20] = [
        b"1. e4 e5 1/2-1/2",
        b"1. e4 e5 1-0!",
        b"1. e4 e5 *!?",
        b"1. e4 {a comment}0-1",
        b"1. e4 {1-0 * [Event \"X\"]} e5 0-1",
        b"1. e4 ; 1-0 *\n1... e5 0-1",
        b"1. e4 (1. d4 1-0) e5 0-1",
        b"1. e4 (1. d4 (1. c4 *) d5 *) e5 0-1",
        b"1. e4 ) e5 0-1",
        b"1. e4 $1-0 e5 0-1",
        b"1. e4 e5 $10 0-1",
        b"1. O-O-O O-O 2. 0-0-0 0-0 0-1",
        b"1. e4-e5 e7-e5 11-0 1-01 1-0-1 0-1",
        b"1. e4 -- 2. - e5 0-1",
        b"1. e4 [ e5 [%clk 1] 0-1",
        b"1. e4\n%1-0 *\n1... e5 0-1",
        b"1. e4 % e5 0-1",
        b"1. e4 \xEF\xBB\xBF e5\xEF\xBB\xBF0-1",
        b"1. e4 e5",
        b"1. e4 {left open",
    ];
    let game = |event: &str| vec![BeginTags, tag("Event", event), BeginMovetext, EndGame];
    for movetext in movetexts {
        let input = [b"[Event \"A\"]\n\n", movetext, b"\n\n[Event \"B\"]\n\n1. d4 *\n"].concat();
        let skipped = games_with(&input, |event| {
            if *event == BeginMovetext {
                Control::Skip
            } else {
                Control::Continue
            }
        });
        assert_eq!(skipped, vec![game("A"), game("B")], "{}", movetext.escape_ascii());
    }
}

/// A skipped movetext ends right after its result, or right before the next game's tags, whatever the length of the moves before: the place the test puts the end at, and the one reading gives.
#[test]
fn a_skipped_movetext_ends_at_the_same_byte_after_any_number_of_moves() {
    let endings: [&[u8]; 12] = [
        b"1-0",
        b"0-1",
        b"1/2-1/2",
        b"*",
        b"O-O 1-0",
        b"O-O-O 0-1",
        b"$1-0 1/2-1/2",
        b"$14 1-0",
        b"(1. d4 1-0) *",
        b"{1-0} 0-1",
        b"\xEF\xBB\xBF1-0",
        b"",
    ];
    let next_games: [&[u8]; 2] = [b"\n[Event \"B\"]\n\n1. d4 *\n", b"\n1. d4 *\n"];
    for ending in endings {
        for next in next_games {
            if ending.is_empty() && !next.starts_with(b"\n[") {
                continue;
            }
            for length in 0..=48 {
                let mut input = b"[Event \"A\"]\n\n".to_vec();
                input.extend(b"1. Nf3 Nc6 2. bxc8=Q+ e5 ".iter().cycle().take(length));
                input.push(b' ');
                input.extend_from_slice(ending);
                let end = input.len() + 1;
                input.extend_from_slice(next);
                for control in [Control::Continue, Control::Skip] {
                    let mut reader = Reader::new(&input);
                    let mut recorder = Recorder {
                        events: Vec::new(),
                        control: if control == Control::Skip {
                            |event| {
                                if *event == BeginMovetext {
                                    Control::Skip
                                } else {
                                    Control::Continue
                                }
                            }
                        } else {
                            |_| Control::Continue
                        },
                        moves: false,
                    };
                    assert!(reader.read_game(&mut recorder).is_some());
                    assert_eq!(reader.offset(), end, "{control:?}: {}", input.escape_ascii());
                }
            }
        }
    }
}

/// `Stop` in the movetext ends the game there, its rest read to its end without events, the next game read whole.
#[test]
fn stop_in_the_movetext_ends_the_game_there() {
    let stop_at_variation = games_with(b"1. e4 (1. d4 {inside}) e5 1-0 [Event \"B\"] *", |event| {
        if *event == BeginVariation {
            Control::Stop
        } else {
            Control::Continue
        }
    });
    assert_eq!(
        stop_at_variation,
        vec![
            vec![BeginTags, BeginMovetext, BeginVariation, EndGame],
            vec![
                BeginTags,
                tag("Event", "B"),
                BeginMovetext,
                result(GameResult::Unknown),
                EndGame
            ],
        ]
    );
}

/// Comments before the movetext, a file's heading or a note after the last game's result, are the tags' neighbours: they belong to the game whose tags follow and start no movetext.
#[test]
fn comments_before_the_tags_belong_to_the_game_after_them() {
    assert_eq!(
        games(b"; header\n{note}\n[Event \"A\"]\n\n1. e4 1-0 {after}\n[Event \"B\"] *"),
        vec![
            vec![
                BeginTags,
                comment(" header"),
                comment("note"),
                tag("Event", "A"),
                BeginMovetext,
                result(GameResult::WhiteWins),
                EndGame,
            ],
            vec![
                BeginTags,
                comment("after"),
                tag("Event", "B"),
                BeginMovetext,
                result(GameResult::Unknown),
                EndGame
            ],
        ]
    );
}

/// A tag of the Seven Tag Roster (section 8.1.1), which a game holds once, starts a new game when the game has it already: a game of tags alone keeps them.
#[test]
fn a_roster_tag_met_again_starts_a_new_game() {
    assert_eq!(
        games(b"[Event \"A\"]\n[Result \"*\"]\n\n[Event \"B\"]\n[Annotator \"X\"]\n[Annotator \"Y\"]\n\n1. d4 *"),
        vec![
            vec![BeginTags, tag("Event", "A"), tag("Result", "*"), BeginMovetext, EndGame],
            vec![
                BeginTags,
                tag("Event", "B"),
                tag("Annotator", "X"),
                tag("Annotator", "Y"),
                BeginMovetext,
                result(GameResult::Unknown),
                EndGame,
            ],
        ]
    );
}

/// Read leniently, a tag value ends at a quote followed by its `]`: quotes inside it need no escape, and it may run over lines.
#[test]
fn a_tag_value_ends_at_a_quote_before_its_bracket() {
    assert_eq!(
        games(b"[Event \"The \"Big\" Match\"][Site \"S\"]\n[Annotator \"one\ntwo\"]\n\n1. e4 *"),
        vec![vec![
            BeginTags,
            tag("Event", r#"The "Big" Match"#),
            tag("Site", "S"),
            tag("Annotator", "one\ntwo"),
            BeginMovetext,
            result(GameResult::Unknown),
            EndGame,
        ]]
    );
}

/// A tag value with no closing quote ends, unterminated, at a blank line or a line opening a tag; the movetext after the blank line is read.
#[test]
fn an_unterminated_tag_value_ends_at_a_blank_line() {
    assert_eq!(
        games(b"[Event \"A\n\n1. e4 *"),
        vec![vec![
            BeginTags,
            error(PgnErrorKind::UnterminatedTagValue, 7),
            BeginMovetext,
            result(GameResult::Unknown),
            EndGame
        ]]
    );
}

/// The recovery from a malformed tag skips quoted text, a `]` in it included.
#[test]
fn a_malformed_tag_is_skipped_past_its_quoted_text() {
    assert_eq!(
        games(b"[Event x \"a]b\"]\n[Site \"S\"]\n\n1. e4 *"),
        vec![vec![
            BeginTags,
            error(PgnErrorKind::MalformedTag, 0),
            tag("Site", "S"),
            BeginMovetext,
            result(GameResult::Unknown),
            EndGame,
        ]]
    );
}

/// A brace comment left open ends, unterminated, at a line opening a tag, so the games after it are read; a line starting `[%`, a command inside a comment, opens none.
#[test]
fn an_unterminated_comment_ends_at_a_line_opening_a_tag() {
    assert_eq!(
        games(b"[Event \"A\"]\n\n1. e4 {oops 1-0\n\n[Event \"B\"]\n\n1. d4 {a\n[%clk 0:01]\nb} *"),
        vec![
            vec![
                BeginTags,
                tag("Event", "A"),
                BeginMovetext,
                error(PgnErrorKind::UnterminatedComment, 19),
                EndGame
            ],
            vec![
                BeginTags,
                tag("Event", "B"),
                BeginMovetext,
                comment("a\n[%clk 0:01]\nb"),
                result(GameResult::Unknown),
                EndGame,
            ],
        ]
    );
}

/// A tag whose value closes but lacks its `]` ends at its line, so the movetext after it is read, and the next game too.
#[test]
fn a_tag_missing_its_bracket_ends_at_its_line() {
    assert_eq!(
        games(b"[Event \"A\"\n1. e4 e5 1-0\n\n[Event \"B\"]\n\n1. d4 *"),
        vec![
            vec![
                BeginTags,
                error(PgnErrorKind::MalformedTag, 0),
                BeginMovetext,
                result(GameResult::WhiteWins),
                EndGame
            ],
            vec![
                BeginTags,
                tag("Event", "B"),
                BeginMovetext,
                result(GameResult::Unknown),
                EndGame
            ],
        ]
    );
}

/// A tag value left open, its movetext on the next line with no blank line between, ends at its own line: a value runs over lines only to a closing quote and `]` before a blank line or a line opening a tag.
#[test]
fn an_unterminated_tag_value_ends_at_its_line_when_no_close_follows() {
    assert_eq!(
        games(b"[Event \"A]\n1. e4 e5 1-0\n[Event \"B\"]\n1. d4 *"),
        vec![
            vec![
                BeginTags,
                error(PgnErrorKind::UnterminatedTagValue, 7),
                BeginMovetext,
                result(GameResult::WhiteWins),
                EndGame
            ],
            vec![
                BeginTags,
                tag("Event", "B"),
                BeginMovetext,
                result(GameResult::Unknown),
                EndGame
            ],
        ]
    );
}

/// A `*` written against the move before it is the result, ending its game (section 7: `*` is a token of its own).
#[test]
fn a_result_glued_to_a_move_ends_the_game() {
    let game = vec![BeginTags, BeginMovetext, result(GameResult::Unknown), EndGame];
    assert_eq!(games(b"1. e4 e5*\n\n1. d4 d5 *"), vec![game.clone(), game]);
}

/// A `[` in the movetext ends the game only when it opens a tag pair, a name after it; a stray one is a word of the movetext.
#[test]
fn a_stray_bracket_in_the_movetext_ends_no_game() {
    assert_eq!(
        games(b"1. e4 [ e5 1-0\n"),
        vec![vec![BeginTags, BeginMovetext, result(GameResult::WhiteWins), EndGame]]
    );
}

/// Comments after the last game, with nothing after them, belong to no game; one left open is still reported.
#[test]
fn comments_after_the_last_game_start_none() {
    assert_eq!(
        games(b"[Event \"A\"] 1. e4 1-0 {annotated by X}\n; and a line\n"),
        vec![vec![
            BeginTags,
            tag("Event", "A"),
            BeginMovetext,
            result(GameResult::WhiteWins),
            EndGame
        ]]
    );
    assert_eq!(
        games(b"1. e4 1-0 {oops")[1],
        vec![
            BeginTags,
            BeginMovetext,
            error(PgnErrorKind::UnterminatedComment, 10),
            EndGame
        ]
    );
}

/// Comments before a tag that starts a new game, a Seven Tag Roster tag met again, belong to that new game.
#[test]
fn comments_before_a_repeated_roster_tag_belong_to_the_new_game() {
    assert_eq!(
        games(b"[Event \"A\"]\n{Game two}\n[Event \"B\"]\n1. d4 *"),
        vec![
            vec![BeginTags, tag("Event", "A"), BeginMovetext, EndGame],
            vec![
                BeginTags,
                comment("Game two"),
                tag("Event", "B"),
                BeginMovetext,
                result(GameResult::Unknown),
                EndGame
            ],
        ]
    );
}

/// A tag value left open, a quote on a later line with no `]` after it, is still unterminated at its first line, whose next lines are the movetext.
#[test]
fn a_stray_quote_after_an_open_value_leaves_it_unterminated() {
    assert_eq!(
        games(b"[Event \"A\n1. e4 {He said \"hi\"} e5 1-0\n\n[Event \"B\"]\n\n1. d4 *"),
        vec![
            vec![
                BeginTags,
                error(PgnErrorKind::UnterminatedTagValue, 7),
                BeginMovetext,
                comment(r#"He said "hi""#),
                result(GameResult::WhiteWins),
                EndGame,
            ],
            vec![
                BeginTags,
                tag("Event", "B"),
                BeginMovetext,
                result(GameResult::Unknown),
                EndGame
            ],
        ]
    );
}

/// In a movetext, a comment stays with it: after a game missing its result, the comments before the next game's tags are that game's, read without looking ahead.
#[test]
fn comments_at_the_end_of_a_movetext_missing_its_result_stay_with_it() {
    assert_eq!(
        games(b"[Event \"A\"]\n\n1. e4 e5\n{Game B notes}\n[Event \"B\"]\n1. d4 *"),
        vec![
            vec![
                BeginTags,
                tag("Event", "A"),
                BeginMovetext,
                comment("Game B notes"),
                EndGame
            ],
            vec![
                BeginTags,
                tag("Event", "B"),
                BeginMovetext,
                result(GameResult::Unknown),
                EndGame
            ],
        ]
    );
}

/// Section 8.2.4: a NAG is `$` and a number from 0 to 255, given in its place, in variations too.
#[test]
fn nags_are_read_from_their_number() {
    assert_eq!(
        games(include_bytes!("fixtures/nags.pgn")),
        vec![vec![
            BeginTags,
            tag("Event", "NAGs"),
            BeginMovetext,
            Event::Nag(1),
            Event::Nag(0),
            Event::Nag(255),
            BeginVariation,
            Event::Nag(14),
            EndVariation,
            result(GameResult::Unknown),
            EndGame,
        ]]
    );
}

/// A NAG above 255, of however many digits, or a `$` with no digit: an error at its `$`.
#[test]
fn a_nag_above_255_or_without_digits_is_an_error() {
    assert_eq!(
        games(include_bytes!("fixtures/errors/invalid-nag.pgn")),
        vec![vec![
            BeginTags,
            BeginMovetext,
            error(PgnErrorKind::InvalidNag, 0),
            error(PgnErrorKind::InvalidNag, 5),
            error(PgnErrorKind::InvalidNag, 7),
            Event::Nag(7),
            result(GameResult::Unknown),
            EndGame,
        ]]
    );
}

/// Sections 8.2.2 and 8.2.3: move numbers, with periods or without, glued to their move or alone, are skipped; each move is read as SAN, leniently (decision 0008), and given in the standard's form with the bytes it was read from, in variations too; `0-0` is castling, `0-1` the result.
#[test]
fn moves_are_read_as_san_past_their_numbers() {
    assert_eq!(
        games_with_moves(include_bytes!("fixtures/moves.pgn")),
        vec![vec![
            BeginTags,
            tag("Event", "Moves"),
            BeginMovetext,
            san("e4", "e4"),
            san("e5", "e5"),
            san("Nf3", "Nf3"),
            san("Nc6", "Nc6"),
            san("Bb5", "Bb5"),
            san("O-O", "0-0"),
            san("O-O-O", "O-O-O"),
            san("O-O-O", "0-0-0"),
            san("e8=Q", "e8Q"),
            san("exd5", "ed5"),
            san("Qxe1+", "Qxe1+"),
            san("Rd8#", "Rd8#"),
            BeginVariation,
            san("d4", "d4"),
            BeginVariation,
            san("c3", "c3"),
            EndVariation,
            EndVariation,
            result(GameResult::BlackWins),
            EndGame,
        ]]
    );
}

/// A word that is no SAN, the null move `--` included, is an error at its first byte past the move number, and the moves after it are read.
#[test]
fn a_word_that_is_no_san_is_an_error() {
    let invalid = |error, offset| Event::Error(PgnErrorKind::InvalidSan(error), offset);
    assert_eq!(
        games_with_moves(include_bytes!("fixtures/errors/invalid-san.pgn")),
        vec![vec![
            BeginTags,
            BeginMovetext,
            invalid(SanSyntaxError::NullMove, 3),
            invalid(SanSyntaxError::Role, 6),
            invalid(SanSyntaxError::Role, 11),
            san("e4", "e4"),
            result(GameResult::Unknown),
            EndGame,
        ]]
    );
}

/// A variation skipped is not read: a word inside it that is no SAN gives no error.
#[test]
fn no_move_is_read_in_a_skipped_variation() {
    let skip_variations = |event: &Event| {
        if *event == BeginVariation {
            Control::Skip
        } else {
            Control::Continue
        }
    };
    assert_eq!(
        record(b"1. e4 (1. Zz9 --) e5 *", skip_variations, true),
        vec![vec![
            BeginTags,
            BeginMovetext,
            san("e4", "e4"),
            BeginVariation,
            san("e5", "e5"),
            result(GameResult::Unknown),
            EndGame,
        ]]
    );
}

/// Sections 8.2.3.8 and 8.2.4: the six annotation glyphs, glued to their move or standing alone, are NAGs 1 to 6 given after the move; a check sign comes before them. Any other run of `!` and `?` after a move is a fault at its first byte, the move kept. `e.p.` after an en passant capture, glued or alone, is no part of the move (decision 0008).
#[test]
fn annotation_glyphs_are_nags_after_their_move() {
    assert_eq!(
        games_with_moves(include_bytes!("fixtures/glyphs.pgn")),
        vec![vec![
            BeginTags,
            BeginMovetext,
            san("e4", "e4"),
            Event::Nag(1),
            san("e5", "e5"),
            Event::Nag(2),
            san("Nf3", "Nf3"),
            Event::Nag(3),
            san("Nc6", "Nc6"),
            Event::Nag(4),
            san("Bb5", "Bb5"),
            Event::Nag(5),
            san("a6", "a6"),
            Event::Nag(6),
            san("Ba4", "Ba4"),
            Event::Nag(1),
            san("Nf6", "Nf6"),
            Event::Nag(4),
            san("O-O+", "O-O+"),
            Event::Nag(5),
            san("Nf3", "Nf3"),
            error(PgnErrorKind::InvalidNag, 69),
            san("exd6", "exd6"),
            san("exd6", "exd6"),
            san("exd6", "exd6"),
            Event::Nag(1),
            san("exd6", "exd6"),
            Event::Nag(1),
            result(GameResult::Unknown),
            EndGame,
        ]]
    );
}

/// One `.` or `,` ending a move, after its glyph or its `e.p.` too, is the punctuation of a sentence and no part of the move, and neither is a `+` or a `#` standing alone, whose glyph is still given (decision 0011).
#[test]
fn punctuation_after_a_move_is_dropped() {
    assert_eq!(
        games_with_moves(include_bytes!("fixtures/punctuation.pgn")),
        vec![vec![
            BeginTags,
            tag("Event", "Punctuation after the moves"),
            BeginMovetext,
            san("e4", "e4"),
            san("e5", "e5"),
            san("Nf3", "Nf3"),
            Event::Nag(1),
            san("Nc6", "Nc6"),
            Event::Nag(2),
            san("Bb5", "Bb5"),
            san("a6", "a6"),
            san("Ba4", "Ba4"),
            Event::Nag(1),
            san("exd6", "exd6"),
            san("O-O", "0-0"),
            BeginVariation,
            san("d4", "d4"),
            EndVariation,
            san("e8=Q", "e8Q"),
            san("Qxe1+", "Qxe1+"),
            result(GameResult::Unknown),
            EndGame,
        ]]
    );
}

/// Only that is dropped (decision 0011): a second `.`, a word that is no SAN before its comma, a comma alone or after a move number, and two check signs are faults still.
#[test]
fn other_punctuation_is_an_error() {
    let invalid = |error, offset| Event::Error(PgnErrorKind::InvalidSan(error), offset);
    assert_eq!(
        games_with_moves(b"1. e4.. Zz9, e5 , 12, Nf3 ++ *"),
        vec![vec![
            BeginTags,
            BeginMovetext,
            invalid(SanSyntaxError::Suffix, 3),
            invalid(SanSyntaxError::Role, 8),
            san("e5", "e5"),
            invalid(SanSyntaxError::Destination, 16),
            invalid(SanSyntaxError::Destination, 18),
            san("Nf3", "Nf3"),
            invalid(SanSyntaxError::Destination, 26),
            result(GameResult::Unknown),
            EndGame,
        ]]
    );
}

/// A move the visitor answers with `Stop` ends the game before the NAG of its glyph.
#[test]
fn a_glyph_follows_its_move_into_a_stop() {
    let stop_at_moves = |event: &Event| {
        if matches!(event, Event::San(..)) {
            Control::Stop
        } else {
            Control::Continue
        }
    };
    assert_eq!(
        record(b"1. e4! e5 *", stop_at_moves, true),
        vec![vec![BeginTags, BeginMovetext, san("e4", "e4"), EndGame]]
    );
}

/// A glyph glued to a word that is no SAN annotates no move: it is dropped with the word, rather than given after the move before.
#[test]
fn a_glyph_on_a_refused_move_is_dropped() {
    assert_eq!(
        games_with_moves(b"1. e4 Zz9! e5 Xe4!!! *"),
        vec![vec![
            BeginTags,
            BeginMovetext,
            san("e4", "e4"),
            error(PgnErrorKind::InvalidSan(SanSyntaxError::Role), 6),
            san("e5", "e5"),
            error(PgnErrorKind::InvalidSan(SanSyntaxError::Role), 14),
            result(GameResult::Unknown),
            EndGame,
        ]]
    );
}

/// A result with a glyph glued to it still ends its game (section 8.2.6), `*` too, though it ends a word by itself; the glyph annotates no move and is dropped.
#[test]
fn a_result_with_a_glyph_ends_its_game() {
    for (first, ended) in [
        ("1-0!", GameResult::WhiteWins),
        ("*!", GameResult::Unknown),
        ("*?!", GameResult::Unknown),
    ] {
        let input = format!("1. e4 e5 {first}\n[Event \"Next\"]\n*\n");
        assert_eq!(
            games(input.as_bytes()),
            vec![
                vec![BeginTags, BeginMovetext, result(ended), EndGame],
                vec![
                    BeginTags,
                    tag("Event", "Next"),
                    BeginMovetext,
                    result(GameResult::Unknown),
                    EndGame
                ],
            ],
            "{first}"
        );
    }
}

/// A movetext starting on its last tag's line is read, even when the next game's tags follow on the next line: text that can start a movetext, a move number, a move, a result, a variation or a NAG, is not stray.
#[test]
fn a_movetext_on_its_last_tags_line_is_read() {
    for first in ["1. e4 e5", "e4 e5", "(1. d4) e4", "$1 e4"] {
        let input = format!("[Event \"a\"] {first} 1-0\n[Event \"b\"]\n1. d4 *\n");
        assert_eq!(
            games(input.as_bytes()),
            vec![
                vec![BeginTags, tag("Event", "a"), BeginMovetext]
                    .into_iter()
                    .chain(
                        first
                            .starts_with('(')
                            .then_some([BeginVariation, EndVariation])
                            .into_iter()
                            .flatten()
                    )
                    .chain(first.starts_with('$').then_some(Event::Nag(1)))
                    .chain([result(GameResult::WhiteWins), EndGame])
                    .collect::<Vec<_>>(),
                vec![
                    BeginTags,
                    tag("Event", "b"),
                    BeginMovetext,
                    result(GameResult::Unknown),
                    EndGame
                ],
            ],
            "{first}"
        );
    }
}

/// Text after a tag on its line that could start a movetext, but neither ends its line with a result nor comes before a Seven Tag Roster tag the game holds already, is stray: the tags after it stay in the game.
#[test]
fn a_move_like_stray_after_a_tag_keeps_the_tags_together() {
    for stray in ["Nf3", "2024", "...", "("] {
        let input = format!("[Event \"a\"]\n[Site \"b\"] {stray}\n[Date \"c\"]\n\n1. e4 *");
        assert_eq!(
            games(input.as_bytes()),
            vec![vec![
                BeginTags,
                tag("Event", "a"),
                tag("Site", "b"),
                error(PgnErrorKind::MalformedTag, 23),
                tag("Date", "c"),
                BeginMovetext,
                result(GameResult::Unknown),
                EndGame,
            ]],
            "{stray}"
        );
    }
}

/// A movetext on its last tag's line, with no result, before the next game's tags: the repeated Seven Tag Roster tag ends the game.
#[test]
fn a_movetext_on_its_tag_line_ends_at_a_repeated_roster_tag() {
    assert_eq!(
        games_with_moves(b"[Event \"a\"] 1. e4 e5\n[Event \"b\"]\n*"),
        vec![
            vec![
                BeginTags,
                tag("Event", "a"),
                BeginMovetext,
                san("e4", "e4"),
                san("e5", "e5"),
                EndGame
            ],
            vec![
                BeginTags,
                tag("Event", "b"),
                BeginMovetext,
                result(GameResult::Unknown),
                EndGame
            ],
        ]
    );
}

/// Files joined end to end: a byte-order mark between two tokens is skipped, even with no line feed before it, and a `%` right after one that starts a line is in the first column, so it escapes the line.
#[test]
fn a_byte_order_mark_between_tokens_is_skipped() {
    let second = vec![
        BeginTags,
        tag("Event", "B"),
        BeginMovetext,
        result(GameResult::Unknown),
        EndGame,
    ];
    for input in [
        &b"1. e4 *\n\xEF\xBB\xBF% header\n[Event \"B\"]\n1. d4 *"[..],
        b"1. e4 *\xEF\xBB\xBF[Event \"B\"]\n1. d4 *",
    ] {
        assert_eq!(
            games(input),
            vec![
                vec![BeginTags, BeginMovetext, result(GameResult::Unknown), EndGame],
                second.clone()
            ],
            "{}",
            input.escape_ascii()
        );
    }
}

/// A byte-order mark glued to the word before it, a result or a move, ends that word: the joined file's first game keeps its last result or move.
#[test]
fn a_byte_order_mark_ends_the_word_before_it() {
    assert_eq!(
        games_with_moves(b"1. e4 1-0\xEF\xBB\xBF[Event \"B\"]\n1. d4 e5\xEF\xBB\xBF[Event \"C\"]\n*"),
        vec![
            vec![
                BeginTags,
                BeginMovetext,
                san("e4", "e4"),
                result(GameResult::WhiteWins),
                EndGame
            ],
            vec![
                BeginTags,
                tag("Event", "B"),
                BeginMovetext,
                san("d4", "d4"),
                san("e5", "e5"),
                EndGame
            ],
            vec![
                BeginTags,
                tag("Event", "C"),
                BeginMovetext,
                result(GameResult::Unknown),
                EndGame
            ],
        ]
    );
}

/// A line opening a tag pair after a byte-order mark still ends a brace comment left open, so the joined file's games are read.
#[test]
fn a_tag_line_after_a_byte_order_mark_ends_an_open_comment() {
    assert_eq!(
        games(b"1. e4 {open\n\xEF\xBB\xBF[Event \"B\"]\n*"),
        vec![
            vec![
                BeginTags,
                BeginMovetext,
                error(PgnErrorKind::UnterminatedComment, 6),
                EndGame
            ],
            vec![
                BeginTags,
                tag("Event", "B"),
                BeginMovetext,
                result(GameResult::Unknown),
                EndGame
            ],
        ]
    );
}

/// The end-of-file byte of old DOS archives, Ctrl-Z, after the last game is whitespace: it holds no game.
#[test]
fn a_trailing_end_of_file_byte_holds_no_game() {
    assert_eq!(
        games(b"[Event \"x\"]\n\n1. e4 e5 1-0\n\x1A"),
        vec![vec![
            BeginTags,
            tag("Event", "x"),
            BeginMovetext,
            result(GameResult::WhiteWins),
            EndGame
        ]]
    );
}

/// The offsets of the reader before each game, and of the movetext of the game read after it, as the text from each.
fn cuts(input: &[u8]) -> Vec<(String, String)> {
    let mut reader = Reader::new(input);
    let mut cuts = Vec::new();
    let text = |from: usize| String::from_utf8_lossy(&input[from..]).into_owned();
    loop {
        let start = reader.offset();
        if reader.read_game(&mut Ending).is_none() {
            assert_eq!(reader.offset(), input.len(), "nothing is left after the last game");
            return cuts;
        }
        cuts.push((text(start), text(reader.movetext_offset())));
    }
}

/// A visitor that keeps nothing.
struct Ending;

impl Visitor<'_> for Ending {
    type Output = ();

    fn end_game(&mut self) {}
}

/// The reader's offset is where the next game starts, blanks, marks and escaped lines before it passed over, and its movetext's where its last tag ends, broken or not.
#[test]
fn the_reader_gives_where_games_and_movetexts_start() {
    let of = |start: &str, movetext: &str| (start.to_owned(), movetext.to_owned());
    assert_eq!(
        cuts(b"\xEF\xBB\xBF% escaped\n[A \"a\"]\n{c} [B \"b\"] 1. e4 *"),
        [of("[A \"a\"]\n{c} [B \"b\"] 1. e4 *", " 1. e4 *")]
    );
    assert_eq!(cuts(b" 1. e4 *"), [of("1. e4 *", "1. e4 *")]);
    assert_eq!(
        cuts(b"[A \"a\"]\n[B.2 \"b\"] 1. e4"),
        [of("[A \"a\"]\n[B.2 \"b\"] 1. e4", " 1. e4")]
    );
    assert_eq!(
        cuts(b"[A \"a\"]\n\n* \n\n{c}\n[B \"b\"]"),
        [
            of("[A \"a\"]\n\n* \n\n{c}\n[B \"b\"]", "\n\n* \n\n{c}\n[B \"b\"]"),
            of("{c}\n[B \"b\"]", "")
        ]
    );
}
