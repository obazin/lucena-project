# Frozen values

Some of lucena's outputs are stored by the programs that use it, and compared later: its Zobrist hashes, and the text of its FEN, EPD, SAN and UCI writers. A change to one of them leaves every build green and the stored data silently wrong.

## Mandatory

- A released hash definition is frozen: its key table, its byte order, its en passant handling. A different hash is a new type, published beside the old one.
- A test pins the hash of reference positions, with the expected values from an independent source (the PolyGlot reference hashes).
- A change to what a writer outputs for a given input (FEN, EPD, SAN, UCI) is a breaking change: `lucena/CHANGELOG.md` names it, and the version says so.

## Forbidden

- Changing a released hash's keys, byte order or en passant handling.
- Changing a writer's output as a side effect of another change.
