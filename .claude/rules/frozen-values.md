# Frozen values

Some of lucena's outputs are stored by the programs that use it, and compared later: its Zobrist hashes, the text of its FEN, EPD, SAN and UCI writers, and the main line of a game with its hash (`crates/edwards/docs/main-line.md`). A change to one of them leaves every build green and the stored data silently wrong.

## Mandatory

- A released hash definition is frozen: its key table, its byte order, its en passant handling. A different hash is a new type, published beside the old one.
- A test pins the hash of reference positions, with the expected values from an independent source (the PolyGlot reference hashes).
- The text and the hash of a main line never change for a game that has one: the cases of `crates/edwards/tests/fixtures/main_line_cases.json` keep their expected values, computed with `sha256sum`, and a released case is never removed.
- A change to what a writer outputs for a given input (FEN, EPD, SAN, UCI) is a breaking change: `CHANGELOG.md` names it, and the version says so.

## Forbidden

- Changing a released hash's keys, byte order or en passant handling.
- Changing a writer's output as a side effect of another change.
- Editing an expected value of the main line's conformance suite, or removing a case, to make a test pass.
