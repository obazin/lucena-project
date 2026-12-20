//! A fixed-seed random number generator for the tests: random boards and sets, the same on every run (`.claude/rules/testing.md`).

/// The xorshift64 generator (George Marsaglia, "Xorshift RNGs", 2003): a seed gives a fixed sequence.
pub(crate) struct Xorshift(u64);

impl Xorshift {
    /// The generator from `seed`, which must not be zero: zero would give zero forever.
    pub(crate) const fn new(seed: u64) -> Xorshift {
        assert!(seed != 0, "a xorshift seed must not be zero");
        Xorshift(seed)
    }

    /// The next number of the sequence.
    pub(crate) fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// A number below `bound`, which must not be zero, for picking from a list of `bound` items.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the remainder is below bound, which is a usize"
    )]
    pub(crate) fn below(&mut self, bound: usize) -> usize {
        (self.next() % bound as u64) as usize
    }
}
