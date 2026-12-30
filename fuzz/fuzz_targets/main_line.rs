//! Fuzzes the main line of a game (`just fuzz main_line`): each input is a game, its start read from its tags and its main line written. The text holds the start and legal moves alone, read back one by one, and the replayer starts the game from the same position (decision 0017); a panic, a hang or a text that does not replay is a finding, fixed under a failing test and a case of `crates/edwards/tests/fixtures/main_line_cases.json`.

#![no_main]

use edwards::{Control, GameResult, GameStart, Reader, Replay, ReplayHandler, main_line, main_line_hash};
use libfuzzer_sys::fuzz_target;
use lucena::{Move, Position, San, Uci};

/// The position before the first move the replayer plays in a game, if it plays one: a tag starting another game would otherwise end the first before its moves.
#[derive(Default)]
struct StartOfReplay {
    first: Option<Position>,
}

impl ReplayHandler<'_> for StartOfReplay {
    type Output = Option<Position>;

    fn chess_move(&mut self, position: &Position, _: Move, _: San) -> Control {
        self.first = Some(*position);
        Control::Stop
    }

    fn end_game(&mut self, _: &Position, _: Option<GameResult>) -> Self::Output {
        self.first
    }
}

fuzz_target!(|input: &[u8]| {
    let Ok(start) = GameStart::of_game(input) else {
        return;
    };
    let line = main_line(start, input);
    assert_eq!(
        line.is_ok(),
        main_line_hash(b"", start, input).is_ok(),
        "a text without a hash, or a hash without a text"
    );
    let Ok(text) = line else {
        return;
    };
    let mut position = start.position();
    let replayed = Reader::new(input).read_game(&mut Replay::new(StartOfReplay::default()));
    if let Some(replayed) = replayed.flatten() {
        assert_eq!(
            replayed.epd_with_legal_en_passant().to_string(),
            position.epd_with_legal_en_passant().to_string(),
            "the replayer and the main line start from two positions"
        );
    }
    let moves = if start.is_standard() {
        text.as_str()
    } else {
        let start_fields = position.epd_with_legal_en_passant().to_string();
        text.strip_prefix(&start_fields)
            .and_then(|rest| rest.strip_prefix(' '))
            .expect("the text begins with its start")
    };
    for word in moves.split(' ') {
        let chess_move = Uci::parse(word)
            .expect("the text holds UCI moves")
            .to_move(&position)
            .expect("the text holds legal moves");
        position = position.play_unchecked(chess_move);
    }
});
