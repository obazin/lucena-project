# 0004: EPD operations are kept as read

Date: 2026-12-21. Status: accepted.

## Context

An EPD record is the four position fields of FEN followed by operations (PGN standard, section 16.2): an opcode, its operands, a semicolon. The standard defines many opcodes, lets programs add their own, and says that "any given opcode appears at most once per EPD record" (section 16.2.4.1). It allows an optional plus sign on integer operands. The clocks, FEN's last two fields, move to the `hmvc` and `fmvn` operations. Programs write EPD loosely, with extra blanks, and some repeat opcodes. Decision 0002 settles FEN; this one settles what EPD adds.

## Decision

- An `Epd` keeps its operations as read, each operand as written, a string with its quotes, and writes them back unchanged; what an operation means is left to the program that reads it. `hmvc` and `fmvn` alone are read, into the clocks of the setup, which are otherwise 0 and 1.
- Strict reading (`Epd::parse`) follows sections 16.2.3 and 16.2.4: single spaces between the fields, the operations and the operands; an opcode of a letter and up to 14 letters, digits or underscores; a string of fewer than 256 bytes of printing ASCII; each operation ended by `;`.
- An opcode repeated is refused by both readers, `DuplicateOpcode`: the standard forbids it, and a repeat kept by the lenient reader would be written into a record the strict reader refuses.
- `hmvc` and `fmvn` take digits only, as FEN's counters do, without the plus sign the standard allows; `fmvn 0` is refused by both readers, so that the clocks and the operations always agree.
- Lenient reading (`Epd::parse_lenient`) loosens whitespace only: spaces and tabs, any number of them, before, between and after the fields, the operations and the operands. The inside of a string, a line break, a repeat and `fmvn 0` are read as strictly.
- A spacing fault before or between the four fields is `Field(Whitespace)`, as in FEN; one after them, among the operations, is `Spacing`, so that `Field` always means the position fields are at fault.

## Consequences

- Every record either reader accepts is written back as one `Epd::parse` reads equal.
- A suite with repeated opcodes, a signed clock or `fmvn 0` is refused, even leniently.
- Reading `bm`, `am` and `pv` operands as moves comes with SAN, milestone 4, on top of the operands kept here.
