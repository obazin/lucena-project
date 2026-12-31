# 0024: The API exposes contracts, and presumes no use

Date: 2026-12-31. Status: accepted.

## Context

lucena is a public library: what the programs built on it do is not known, and cannot be. A choice justified by what callers are thought to do, such as replaying games or searching, is a guess, and imposes its cost on those it guessed wrong. The cost is real where a function gives a whole answer and a caller wants a part: the bench of `docs/performance.md` finds one square's moves by generating every move, and a SAN without its sign by looking for a reply to the check.

## Decision

- Each public function is a contract: it states what it gives, and gives exactly that. A caller chooses by what it states.
- A cost that some callers do not need is not imposed on all of them when a contract of its own can carry it. The part is offered beside the whole, which keeps its answer and its speed.
- A choice is justified by the contract, what it promises and what the promise costs, measured; never by a guessed use.
- What stays in the common contracts, though a caller may not need it, stays for a stated reason:
  - the captured role in `Move`: a move says what it does without the position, for 4 % of a walk of the moves; leaving it out would take a second type of move, and two forms of each function that takes one;
  - the hash in `Position`: kept, it is a read at any position, for 9 % of `play_unchecked`;
  - the checkers and the pins in `Position`: every question of legality reads them, for 38 % of `play_unchecked`; without them each question would compute them again.
- A capability still enters `docs/scope.md` before the API (`.claude/rules/api.md`): a contract is added for what it gives, not because it could be.

## Consequences

- `Position::legal_moves_within` and `Position::legal_captures` give a part of the legal moves without generating the others; `Position::legal_moves` does not change.
- lucena is compared with another library contract by contract (`docs/evaluation.md`): a function that promises more is not slower for nothing, and one that has no counterpart is said to be missing.
- The API grows by a function for a part that is worth its own; each is one more item to keep.
