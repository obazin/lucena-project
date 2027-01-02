# 0027: NEON is a feature of edwards

Date: 2027-01-02. Status: accepted.

## Context

A skipped movetext is scanned for the bytes that may matter in blocks of sixteen, which the compiler tests at once from safe and portable code. That code cannot say where in a block the byte is, so it looks again one byte at a time, and larger blocks make it slower. The NEON instructions, which every `AArch64` processor of Apple has, test sixty-four bytes at once and give the place of the byte. Rust reaches them through `unsafe`, which edwards does without, and which `.claude/rules/performance.md` allows only for a gain that is measured.

Building with `-C target-cpu=native` is no substitute: the default target of macOS has NEON already, and on an Apple M5 Pro the flag moves most works by less than 5 %, some of them the wrong way.

## Decision

- The scan with NEON is behind the feature `neon` of edwards, off by default. Without the feature, edwards holds no `unsafe`.
- The feature changes no answer: a skipped game ends at the same byte. It has no effect on another processor, where the portable scan is compiled, so a program may turn it on for every target.
- The `unsafe` is in one module, `crates/edwards/src/tokens/skipping/neon.rs`: the call of a function that uses NEON, and the load of sixteen bytes from a reference to them. The table of the bytes that may matter stays the one definition of them: the module's own tables are compared with it when they are compiled.
- NEON is used nowhere else. The end of a tag's value gains nothing from it, and the attackers of a square too little to bring `unsafe` into the rules of chess.

## Consequences

- Two scans give one answer, so the tests of the scan run with the feature and without it: `just check` runs both, and CI runs the feature on macOS, the one system of its tests where it has an effect.
- The other jobs of CI run on `x86-64`, where the scan is not compiled: its lints, its fuzzing and its speed are checked on an `AArch64` machine alone, by `just check`, `just fuzz reader` and `just bench --features lucena-edwards/neon`. The count of instructions (`just performance`) is that of the portable scan.
- The figures of `docs/performance.md` are those of the default features, unless they name `neon`.
