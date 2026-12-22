//! Fuzzes judith-pgn's replayer (`just fuzz replay`): each input is replayed to its end with a handler answering tags, moves and faults with `Continue`, `Skip` and `Stop` in turn, as `crates/judith-pgn/tests/robustness.rs` replays its inputs. Each move given is checked legal in its position, the only legal move its SAN names, and read back to itself from the SAN judith writes for it, and each game ends once; a panic, a hang or a game that takes no byte is a finding, fixed under a failing test and kept among the robustness tests' fixtures.

#![no_main]

use judith::{Move, Position, Role, San};
use judith_pgn::{Control, GameResult, Reader, Replay, ReplayError, ReplayHandler};
use libfuzzer_sys::fuzz_target;

/// Whether `chess_move` is a move `san` names: castling to its side, or a move that is not castling, by the role, to the destination and with the promotion written, from the origin's file and rank where the SAN writes them, a pawn's file being the destination's when none is written.
fn names(san: San, chess_move: Move) -> bool {
    match (san.castling_side(), san.destination()) {
        (Some(side), _) => chess_move.castling_side() == Some(side),
        (None, Some(destination)) => {
            let origin_file = if san.role() == Some(Role::Pawn) {
                Some(san.origin_file().unwrap_or(destination.file()))
            } else {
                san.origin_file()
            };
            chess_move.castling_side().is_none()
                && san.role() == Some(chess_move.role())
                && destination == chess_move.destination()
                && san.promotion() == chess_move.promotion()
                && origin_file.is_none_or(|file| file == chess_move.origin().file())
                && san.origin_rank().is_none_or(|rank| rank == chess_move.origin().rank())
        }
        (None, None) => false,
    }
}

/// A replay handler checking each move against the rules, answering with the same control, counting the games ended.
struct CheckingReplay {
    control: Control,
    games: usize,
}

impl ReplayHandler<'_> for CheckingReplay {
    type Output = ();

    fn tag(&mut self, _: &[u8], _: &[u8]) -> Control {
        self.control
    }

    fn chess_move(&mut self, position: &Position, chess_move: Move, san: San) -> Control {
        assert!(
            position.legal_moves().contains(chess_move),
            "{san} given as an illegal move in {}",
            position.fen()
        );
        let named = position
            .legal_moves()
            .iter()
            .filter(|candidate| names(san, *candidate))
            .count();
        assert!(
            names(san, chess_move) && named == 1,
            "{san} given as {}, one of {named} legal moves it names, in {}",
            judith::Uci::from_move(chess_move),
            position.fen()
        );
        let written = San::from_move(position, chess_move);
        assert_eq!(
            written.to_move(position),
            Ok(chess_move),
            "{san} given as a move whose SAN, {written}, reads back to another in {}",
            position.fen()
        );
        self.control
    }

    fn error(&mut self, _: ReplayError) -> Control {
        self.control
    }

    fn end_game(&mut self, _: &Position, _: Option<GameResult>) {
        self.games += 1;
    }
}

fuzz_target!(|input: &[u8]| {
    for control in [Control::Continue, Control::Skip, Control::Stop] {
        let mut reader = Reader::new(input);
        let mut replay = Replay::new(CheckingReplay { control, games: 0 });
        let mut games = 0;
        while reader.read_game(&mut replay).is_some() {
            games += 1;
            assert!(games <= input.len(), "more games than bytes");
        }
        assert_eq!(replay.handler().games, games, "a game ended other than once");
    }
});
