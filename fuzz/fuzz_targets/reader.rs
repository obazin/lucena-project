//! Fuzzes edwards's reader (`just fuzz reader`): each input is read to its end under `Continue`, `Skip` and `Stop`, as `crates/edwards/tests/robustness.rs` reads its inputs. Each is also read with its movetexts alone skipped, and every game then ends where it ends when read. A panic, a hang, a game that takes no byte, a game that ends elsewhere when skipped, or events growing faster than the input is a finding, fixed under a failing test and kept among the robustness tests' fixtures.

#![no_main]

use edwards::{Control, GameResult, Nag, PgnError, Reader, Visitor};
use libfuzzer_sys::fuzz_target;
use lucena::San;

/// A visitor answering every event with the same control, but for the start of a movetext, which has its own, counting the events and failing at the first past its limit.
struct Answering {
    control: Control,
    movetext: Control,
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
        self.answer();
        self.movetext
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

/// Reads `input` to its end, the visitor answering `movetext` at the start of each movetext and `control` to every other event, and returns where the tags and the movetext of each game end.
fn ends(input: &[u8], control: Control, movetext: Control) -> Vec<(usize, usize)> {
    let mut reader = Reader::new(input);
    let mut visitor = Answering {
        control,
        movetext,
        events: 0,
        limit: 8 * (input.len() + 1),
    };
    let mut ends = Vec::new();
    while reader.read_game(&mut visitor).is_some() {
        ends.push((reader.movetext_offset(), reader.offset()));
        assert!(ends.len() <= input.len(), "more games than bytes");
    }
    ends
}

fuzz_target!(|input: &[u8]| {
    let read = ends(input, Control::Continue, Control::Continue);
    let skipped = ends(input, Control::Continue, Control::Skip);
    assert_eq!(skipped, read, "a game ends elsewhere when its movetext is skipped");
    for control in [Control::Skip, Control::Stop] {
        ends(input, control, control);
    }
});
