//! The scan of a skipped movetext with the NEON instructions of `AArch64` (feature `neon`, `docs/decisions/0027-neon-is-a-feature-of-edwards.md`).
//!
//! It passes sixty-four bytes at a time, and finds in a block the very byte that may matter, where the portable scan passes sixteen and then looks at them one by one. It gives the same answer.

use core::arch::aarch64::{
    uint8x16_t, vandq_u8, vdupq_n_u8, vget_lane_u64, vld1q_u8, vorrq_u8, vqtbl1q_u8, vreinterpret_u64_u8,
    vreinterpretq_u16_u8, vshrn_n_u16, vshrq_n_u8, vtstq_u8,
};
use core::ops::ControlFlow;

use super::MAY_MATTER;

/// The bytes of a vector.
const VECTOR: usize = 16;

/// The bytes tested at once: four vectors.
const BLOCK: usize = 4 * VECTOR;

/// The groups of bytes that may matter a byte belongs to by its low four bits, one bit each: `%`, `(`, `)`, `*` and `-`; then `;`, `[` and `{`; then 0xEF.
const GROUPS_OF_LOW_BITS: [u8; VECTOR] = [0, 0, 0, 0, 0, 1, 0, 0, 1, 1, 1, 2, 0, 1, 0, 4];

/// The same groups by a byte's high four bits. A byte may matter when its two halves share a group.
const GROUPS_OF_HIGH_BITS: [u8; VECTOR] = [0, 0, 1, 2, 0, 2, 0, 2, 0, 0, 0, 0, 0, 0, 4, 0];

/// The two tables say of every byte what [`MAY_MATTER`] says, or the build fails.
const _: () = {
    let mut byte = 0;
    while byte < 256 {
        let shared = GROUPS_OF_LOW_BITS[byte & 0xF] & GROUPS_OF_HIGH_BITS[byte >> 4];
        assert!(
            (shared != 0) == MAY_MATTER[byte],
            "the groups and the table of the bytes that may matter differ"
        );
        byte += 1;
    }
};

/// Looks for the first byte of `rest` that may matter from `from` on, in whole blocks: `Break` with its index, or `Continue` with the index of the first byte not tested, less than a block from the end.
#[inline]
#[expect(
    unsafe_code,
    reason = "a function using NEON is called from one that does not declare it"
)]
pub(super) fn scan(rest: &[u8], from: usize) -> ControlFlow<usize, usize> {
    // SAFETY: the function asks for NEON alone, and this module is compiled only where `target_feature = "neon"` holds, for a processor that has it.
    unsafe { scan_blocks(rest, from) }
}

/// [`scan`], with NEON.
#[inline]
#[target_feature(enable = "neon")]
fn scan_blocks(rest: &[u8], from: usize) -> ControlFlow<usize, usize> {
    let mut passed = from;
    while let Some(block) = rest.get(passed..).and_then(<[u8]>::first_chunk::<BLOCK>) {
        let (vectors, _) = block.as_chunks::<VECTOR>();
        let [first, second, third, fourth] = [0, 1, 2, 3].map(|index| that_may_matter(load(&vectors[index])));
        let any = vorrq_u8(vorrq_u8(first, second), vorrq_u8(third, fourth));
        if mask(any) != 0 {
            for (index, found) in [first, second, third, fourth].into_iter().enumerate() {
                let found = mask(found);
                if found != 0 {
                    return ControlFlow::Break(passed + index * VECTOR + (found.trailing_zeros() / 4) as usize);
                }
            }
        }
        passed += BLOCK;
    }
    ControlFlow::Continue(passed)
}

/// The sixteen bytes as a vector, the first one in the lowest lane: one load, where building the vector from integers, with no pointer, takes two.
#[inline]
#[target_feature(enable = "neon")]
#[expect(unsafe_code, reason = "the load of a whole vector takes a pointer")]
fn load(bytes: &[u8; VECTOR]) -> uint8x16_t {
    // SAFETY: the pointer comes from a reference to sixteen bytes, the number read, and the load asks for no alignment.
    unsafe { vld1q_u8(bytes.as_ptr()) }
}

/// For each byte, 0xFF when it may matter, else 0.
#[inline]
#[target_feature(enable = "neon")]
fn that_may_matter(bytes: uint8x16_t) -> uint8x16_t {
    let low = vqtbl1q_u8(load(&GROUPS_OF_LOW_BITS), vandq_u8(bytes, vdupq_n_u8(0xF)));
    let high = vqtbl1q_u8(load(&GROUPS_OF_HIGH_BITS), vshrq_n_u8::<4>(bytes));
    vtstq_u8(low, high)
}

/// Four bits for each byte of `found`, the first byte's the lowest: set when the byte is 0xFF, clear when it is 0.
#[inline]
#[target_feature(enable = "neon")]
fn mask(found: uint8x16_t) -> u64 {
    vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(vreinterpretq_u16_u8(found))))
}

#[cfg(test)]
mod tests {
    use super::{BLOCK, scan};
    use core::ops::ControlFlow;

    /// The scan itself passes the whole blocks and finds a byte in any of them, which no answer of the reader shows: the portable scan after it would find the byte too, only later.
    #[test]
    fn whole_blocks_are_tested_by_the_scan() {
        for from in [0, 8] {
            for left in [0, 1, BLOCK - 1] {
                let mut input = vec![b'e'; from + 2 * BLOCK + left];
                assert_eq!(scan(&input, from), ControlFlow::Continue(from + 2 * BLOCK));
                for stop in from..from + 2 * BLOCK {
                    input[stop] = b'(';
                    assert_eq!(scan(&input, from), ControlFlow::Break(stop));
                    input[stop] = b'e';
                }
            }
        }
    }

    /// Less than a block is left to the portable scan, whatever it holds.
    #[test]
    fn less_than_a_block_is_left() {
        assert_eq!(scan(&[b'('; BLOCK - 1], 0), ControlFlow::Continue(0));
    }
}
