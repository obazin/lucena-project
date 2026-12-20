//! The magic numbers of judith's slider attack tables: `magics` searches them and writes `crates/judith/src/attacks/magic_numbers.rs`.
//!
//! A fancy magic bitboard (Chess Programming Wiki, "Magic Bitboards") turns the occupied squares a rook or a bishop could be blocked by into an index of its attack table, by one multiplication and one shift; the multiplier, the magic number, is found by trial. The search runs here, with a fixed seed, so the numbers judith compiles are reproducible: running `just magics` again rewrites the same file. The masks and rays below are written apart from judith's own, and judith's build checks every number against its own masks: a number that fits only the masks here fails that build.

use std::process::ExitCode;

use crate::workspace;

/// The seed of the search. Changing it changes every number, and the committed file with them.
pub(crate) const SEED: u64 = 0x5EED_0F4A_71D1_7001;

/// Where the numbers are written, from the workspace root.
const OUTPUT: &str = "crates/judith/src/attacks/magic_numbers.rs";

/// The two pieces that slide along rays: the rook (files and ranks) and the bishop (diagonals). The queen is both.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Slider {
    Rook,
    Bishop,
}

impl Slider {
    /// The four directions of the slider, as (file, rank) steps.
    fn directions(self) -> [(i8, i8); 4] {
        match self {
            Slider::Rook => [(0, 1), (1, 0), (0, -1), (-1, 0)],
            Slider::Bishop => [(1, 1), (1, -1), (-1, -1), (-1, 1)],
        }
    }
}

/// The square one step from `square` (an index from 0, a1, to 63, h8), or `None` off the board.
fn step(square: u8, (file_step, rank_step): (i8, i8)) -> Option<u8> {
    let file = i16::from(square % 8) + i16::from(file_step);
    let rank = i16::from(square / 8) + i16::from(rank_step);
    let on_board = (0..8).contains(&file) && (0..8).contains(&rank);
    on_board.then(|| u8::try_from(rank * 8 + file).ok()).flatten()
}

/// The squares the slider on `square` attacks when `occupied` holds the other pieces: each ray up to the first occupied square, that square included.
pub(crate) fn rays(slider: Slider, square: u8, occupied: u64) -> u64 {
    let mut attacks = 0;
    for direction in slider.directions() {
        let mut current = square;
        while let Some(next) = step(current, direction) {
            attacks |= 1 << next;
            if occupied & (1 << next) != 0 {
                break;
            }
            current = next;
        }
    }
    attacks
}

/// The squares whose occupancy changes the slider's attacks from `square`: each ray, without its last square, since a piece there blocks nothing further.
pub(crate) fn mask(slider: Slider, square: u8) -> u64 {
    let mut relevant = 0;
    for direction in slider.directions() {
        let mut current = square;
        while let Some(next) = step(current, direction) {
            if step(next, direction).is_none() {
                break;
            }
            relevant |= 1 << next;
            current = next;
        }
    }
    relevant
}

/// Every subset of `mask`, the empty set first (Chess Programming Wiki, "Traversing Subsets of a Set", the Carry-Rippler trick).
fn subsets(mask: u64) -> Vec<u64> {
    let mut all = Vec::with_capacity(1 << mask.count_ones());
    let mut subset: u64 = 0;
    loop {
        all.push(subset);
        subset = subset.wrapping_sub(mask) & mask;
        if subset == 0 {
            return all;
        }
    }
}

/// Every occupancy of the slider's mask on `square`, with the attacks it leaves.
fn occupancies(slider: Slider, square: u8) -> Vec<(u64, u64)> {
    subsets(mask(slider, square))
        .into_iter()
        .map(|occupancy| (occupancy, rays(slider, square, occupancy)))
        .collect()
}

/// Whether `number` sends each occupancy of `occupancies` (whose mask has `bits` squares) to an entry of its own, or to one holding the same attacks. `table` is scratch space of `1 << bits` entries.
fn spreads(occupancies: &[(u64, u64)], bits: u32, number: u64, table: &mut [u64]) -> bool {
    table.fill(0);
    for &(occupancy, attacks) in occupancies {
        let Ok(index) = usize::try_from(occupancy.wrapping_mul(number) >> (64 - bits)) else {
            return false;
        };
        match table.get_mut(index) {
            Some(entry) if *entry == 0 => *entry = attacks,
            Some(entry) if *entry == attacks => {}
            _ => return false,
        }
    }
    true
}

/// The xorshift64* generator (Sebastiano Vigna, "An experimental exploration of Marsaglia's xorshift generators, scrambled", 2016): a fixed seed gives a fixed sequence.
pub(crate) struct Xorshift64Star(pub(crate) u64);

impl Xorshift64Star {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}

/// The first number the generator gives that has no destructive collision for the slider on `square`. Candidates with few bits set work best, so each is the bitwise and of three draws.
pub(crate) fn search(slider: Slider, square: u8, generator: &mut Xorshift64Star) -> u64 {
    let mask = mask(slider, square);
    let bits = mask.count_ones();
    let occupancies = occupancies(slider, square);
    let mut table = vec![0; 1 << bits];
    loop {
        let candidate = generator.next() & generator.next() & generator.next();
        // A number that sends the mask's bits to few of the index's top bits cannot spread the occupancies; skip it cheaply.
        if (mask.wrapping_mul(candidate) >> 56).count_ones() < 6 {
            continue;
        }
        if spreads(&occupancies, bits, candidate, &mut table) {
            return candidate;
        }
    }
}

/// A number as a Rust hex literal in groups of four digits: `0x0080_0010_2040_0080`.
fn literal(number: u64) -> String {
    let digits = format!("{number:016X}");
    let groups: Vec<&str> = (0..4)
        .filter_map(|group| digits.get(group * 4..group * 4 + 4))
        .collect();
    format!("0x{}", groups.join("_"))
}

/// The name of the square of index `square`, as "e4".
fn name(square: u8) -> String {
    format!("{}{}", char::from(b'a' + square % 8), char::from(b'1' + square / 8))
}

/// The text of the generated file, laid out as rustfmt lays it out.
fn render(rook: &[u64], bishop: &[u64]) -> String {
    let mut lines = vec![
        "//! The magic numbers of the slider attack tables, one per square from a1 to h8.".to_owned(),
        "//!".to_owned(),
        format!(
            "//! Generated by `just magics` (`xtask/src/magic_numbers.rs`) from the seed `{}`: run it again rather than editing this file. Each number sends every occupancy of a square's relevant squares to an entry of the attack table of its own, or to one holding the same attacks (Chess Programming Wiki, \"Magic Bitboards\").",
            literal(SEED)
        ),
    ];
    for (title, constant, numbers) in [("rook", "ROOK", rook), ("bishop", "BISHOP", bishop)] {
        lines.push(String::new());
        lines.push(format!("/// The {title}'s magic numbers, by square index."));
        lines.push(format!("pub(super) const {constant}_MAGIC_NUMBERS: [u64; 64] = ["));
        lines.extend(
            (0..64_u8)
                .zip(numbers)
                .map(|(square, number)| format!("    {}, // {}", literal(*number), name(square))),
        );
        lines.push("];".to_owned());
    }
    lines.push(String::new());
    lines.join("\n")
}

/// The text of the generated file: the rook's numbers then the bishop's, searched square by square from a1 with one generator from `SEED`.
pub(crate) fn generate() -> String {
    let mut generator = Xorshift64Star(SEED);
    let mut numbers = |slider| {
        (0..64_u8)
            .map(|square| search(slider, square, &mut generator))
            .collect::<Vec<u64>>()
    };
    let rook = numbers(Slider::Rook);
    let bishop = numbers(Slider::Bishop);
    render(&rook, &bishop)
}

/// `magics`: writes the generated file.
pub(crate) fn run(arguments: &[String]) -> Result<ExitCode, String> {
    if !arguments.is_empty() {
        return Err("magics takes no argument".to_owned());
    }
    let path = workspace::root().join(OUTPUT);
    if let Some(directory) = path.parent() {
        std::fs::create_dir_all(directory)
            .map_err(|error| format!("cannot create {}: {error}", directory.display()))?;
    }
    // Written beside the target then renamed over it, so an interrupted run leaves the committed file whole.
    let partial = path.with_extension("rs.partial");
    std::fs::write(&partial, generate()).map_err(|error| format!("cannot write {}: {error}", partial.display()))?;
    std::fs::rename(&partial, &path).map_err(|error| {
        // Leave no stray file in the source tree; the rename's error is the one to report.
        let _ = std::fs::remove_file(&partial);
        format!("cannot replace {}: {error}", path.display())
    })?;
    eprintln!("magics: wrote {OUTPUT}");
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{OUTPUT, SEED, Slider, Xorshift64Star, generate, mask, rays, search};
    use crate::workspace;

    /// Whether `number` sends every occupancy of the slider's mask on `square` to an entry of its own, or to one holding the same attacks: checked with a map of its own rather than `spreads`, which the search uses.
    fn has_no_destructive_collision(slider: Slider, square: u8, number: u64) -> bool {
        let mask = mask(slider, square);
        let shift = 64 - mask.count_ones();
        let mut entries = BTreeMap::new();
        // Every subset of the mask, from the binary numbers below 2 to the mask's size.
        (0..1_u64 << mask.count_ones()).all(|choice| {
            let mut occupancy = 0;
            let mut remaining = mask;
            let mut bit = 0;
            while remaining != 0 {
                let lowest = remaining.isolate_lowest_one();
                if choice & (1 << bit) != 0 {
                    occupancy |= lowest;
                }
                remaining ^= lowest;
                bit += 1;
            }
            let attacks = rays(slider, square, occupancy);
            *entries
                .entry(occupancy.wrapping_mul(number) >> shift)
                .or_insert(attacks)
                == attacks
        })
    }

    /// The relevant occupancy bits of each square, a1 to h8, from the Chess Programming Wiki, "Magic Bitboards".
    const ROOK_BITS: [u32; 64] = [
        12, 11, 11, 11, 11, 11, 11, 12, //
        11, 10, 10, 10, 10, 10, 10, 11, //
        11, 10, 10, 10, 10, 10, 10, 11, //
        11, 10, 10, 10, 10, 10, 10, 11, //
        11, 10, 10, 10, 10, 10, 10, 11, //
        11, 10, 10, 10, 10, 10, 10, 11, //
        11, 10, 10, 10, 10, 10, 10, 11, //
        12, 11, 11, 11, 11, 11, 11, 12, //
    ];

    /// The same for the bishop.
    const BISHOP_BITS: [u32; 64] = [
        6, 5, 5, 5, 5, 5, 5, 6, //
        5, 5, 5, 5, 5, 5, 5, 5, //
        5, 5, 7, 7, 7, 7, 5, 5, //
        5, 5, 7, 9, 9, 7, 5, 5, //
        5, 5, 7, 9, 9, 7, 5, 5, //
        5, 5, 7, 7, 7, 7, 5, 5, //
        5, 5, 5, 5, 5, 5, 5, 5, //
        6, 5, 5, 5, 5, 5, 5, 6, //
    ];

    #[test]
    fn the_masks_hold_the_published_number_of_relevant_squares() {
        for square in 0..64_u8 {
            assert_eq!(
                mask(Slider::Rook, square).count_ones(),
                ROOK_BITS[usize::from(square)],
                "rook on {square}"
            );
            assert_eq!(
                mask(Slider::Bishop, square).count_ones(),
                BISHOP_BITS[usize::from(square)],
                "bishop on {square}"
            );
        }
    }

    #[test]
    fn the_tables_hold_102_400_and_5_248_entries() {
        let entries = |slider| {
            (0..64_u8)
                .map(|square| 1_u32 << mask(slider, square).count_ones())
                .sum::<u32>()
        };
        assert_eq!(entries(Slider::Rook), 102_400);
        assert_eq!(entries(Slider::Bishop), 5_248);
    }

    #[test]
    fn a_found_number_maps_every_occupancy_without_a_destructive_collision() {
        let mut generator = Xorshift64Star(SEED);
        for (slider, square) in [
            (Slider::Rook, 0),
            (Slider::Rook, 27),
            (Slider::Bishop, 0),
            (Slider::Bishop, 27),
        ] {
            let number = search(slider, square, &mut generator);
            assert!(has_no_destructive_collision(slider, square, number));
        }
    }

    #[test]
    fn a_number_that_collides_is_refused() {
        assert!(!has_no_destructive_collision(Slider::Rook, 0, 0));
        assert!(!has_no_destructive_collision(Slider::Bishop, 27, 1));
    }

    /// `just magics` rewrites the committed file as it is: no hand edit, and no change to the search that the file does not follow.
    #[test]
    fn the_committed_file_is_what_the_seed_generates() -> Result<(), String> {
        let committed = std::fs::read_to_string(workspace::root().join(OUTPUT)).map_err(|error| error.to_string())?;
        assert_eq!(committed, generate(), "run `just magics`");
        Ok(())
    }
}
