//! Fuzzes lucena-pgn's reader (`just fuzz reader`): each input is read to its end under `Continue`, `Skip` and `Stop`, as `crates/lucena-pgn/tests/robustness.rs` reads its inputs. A panic, a hang, a game that takes no byte or events growing faster than the input is a finding, fixed under a failing test and kept among the robustness tests' fixtures.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lucena::San;
use lucena_pgn::{Control, GameResult, Nag, PgnError, Reader, Visitor};

/// A visitor answering every event with the same control, counting the events and failing at the first past its limit.
struct Answering {
    control: Control,
    events: usize,
    limit: usize,
}

impl Answering {
    fn answer(&mut self) -> Control {
        self.events += 1;
        assert!(self.events <= self.limit, "more than {} events", self.limit);
        self.control
    }
}

impl Visitor<'_> for Answering {
    type Output = ();

    fn begin_tags(&mut self) -> Control {
        self.answer()
    }

    fn tag(&mut self, _: &[u8], _: &[u8]) -> Control {
        self.answer()
    }

    fn begin_movetext(&mut self) -> Control {
        self.answer()
    }

    fn comment(&mut self, _: &[u8]) -> Control {
        self.answer()
    }

    fn san(&mut self, _: San, _: &[u8]) -> Control {
        self.answer()
    }

    fn nag(&mut self, _: Nag) -> Control {
        self.answer()
    }

    fn begin_variation(&mut self) -> Control {
        self.answer()
    }

    fn end_variation(&mut self) -> Control {
        self.answer()
    }

    fn result(&mut self, _: GameResult) -> Control {
        self.answer()
    }

    fn error(&mut self, _: PgnError) -> Control {
        self.answer()
    }

    fn end_game(&mut self) {
        self.answer();
    }
}

fuzz_target!(|input: &[u8]| {
    for control in [Control::Continue, Control::Skip, Control::Stop] {
        let mut reader = Reader::new(input);
        let mut visitor = Answering {
            control,
            events: 0,
            limit: 8 * (input.len() + 1),
        };
        let mut games = 0;
        while reader.read_game(&mut visitor).is_some() {
            games += 1;
            assert!(games <= input.len(), "more games than bytes");
        }
    }
});
