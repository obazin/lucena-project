# Notices

judith's own code is under the MIT licence (`LICENSE`). This file lists the projects it takes ideas or code from, with their licences, as `.claude/rules/clean-room.md` requires.

| Project | Licence | What judith takes |
|---|---|---|
| [jordanbray/chess](https://github.com/jordanbray/chess) | MIT | Design ideas: magic bitboards computed ahead of use, a small copyable board caching checkers and pinned pieces, legal-only move generation with check and pin masks, a move list on the stack holding each piece's set of destinations and counted by popcount (`docs/decisions/0007-the-move-list-holds-destination-sets.md`), checkers and pinned pieces found after a move from the piece moved and the sliders on the opposing king's lines. No code is copied. |
