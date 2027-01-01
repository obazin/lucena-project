# Glossary

Chess programming has a language of its own: half of it comes from the board, half from the processor. This page explains the words that the documents and the code of lucena use, and those any text on the subject takes for granted. Look a word up, or read a section from top to bottom: each goes from the simple idea to what is built on it. A sentence starting with *In lucena* says where the idea lives here.

- [The board in memory](#the-board-in-memory): bitboard, popcount, shift, mailbox, square index, occupancy, role
- [Attacks](#attacks): leaper, slider, ray, blocker, attack table, magic bitboard, PEXT
- [Finding the moves](#finding-the-moves): pseudo-legal and legal moves, checker, pin, check mask, double check, destination set, copy-make
- [Special moves and the end of a game](#special-moves-and-the-end-of-a-game): castling rights, en passant, promotion, null move, ply, clocks, repetition, insufficient material
- [Testing a move generator](#testing-a-move-generator): perft, bulk counting, divide, Kiwipete, differential test, fuzzing
- [Hashing](#hashing): Zobrist hash, PolyGlot, collision, transposition
- [Notations and files](#notations-and-files): FEN, EPD, SAN, UCI, PGN, main line, variation, NAG
- [Pawns and squares](#pawns-and-squares): open file, passed pawn, isolated pawn, weak square, outpost
- [Engine words](#engine-words): search, evaluation, tablebase and others, which lucena leaves out
- [Speed](#speed): hot path, allocation, branch prediction, SIMD, throughput

## The board in memory

**Bitboard.** A set of squares held in one 64-bit number: one bit a square, set when the square is in the set. A chessboard has 64 squares and a processor works on 64 bits at once, a coincidence chess programmers have enjoyed ever since. White's pawns at the start are `0x000000000000FF00`:

```text
8  . . . . . . . .
7  . . . . . . . .
6  . . . . . . . .
5  . . . . . . . .
4  . . . . . . . .
3  . . . . . . . .
2  1 1 1 1 1 1 1 1
1  . . . . . . . .
   a b c d e f g h
```

Questions about sets become single instructions: the squares in both sets are `a & b`, those in either `a | b`, those not in a set `!a`. *In lucena*, `Bitboard`.

**Popcount.** The number of bits set in a number, so the number of squares in a bitboard. Most processors have an instruction for it, which is why counting moves can be much cheaper than listing them.

**Shift.** Moving every bit of a number by the same distance. With a1 as bit 0 and a2 as bit 8, shifting by 8 moves a whole set of squares up one rank: eight pawns advance in one operation.

**Square index.** The number given to a square. lucena, like many programs, counts from 0 for a1 to 7 for h1, then 8 for a2, up to 63 for h8. *In lucena*, `Square`.

**Mailbox.** The other way to hold a board: an array with, for each square, what stands on it. It answers "what is on e4?" at once, where bitboards answer "where are the knights?" at once. Some programs keep both.

**Occupancy.** The set of squares where anything stands. Sliding pieces need it, since it is what stops them.

**Role.** What a piece is without its colour: pawn, knight, bishop, rook, queen or king. Other libraries say *piece type*, or call the role *piece*. *In lucena*, a `Piece` is a `Role` and a `Color`.

## Attacks

**Attack.** A piece attacks a square when it could capture there, whether or not it may move now. A pawn attacks the two squares diagonally ahead, not the one it advances to.

**Leaper.** A piece whose reach does not depend on the others: the knight and the king. Their attacks are read from a table with one bitboard a square.

**Slider.** A bishop, a rook or a queen, which goes on until something stops it. Its attacks depend on the occupancy, and finding them fast is the classic problem of the field.

**Ray.** The squares from a square to the edge of the board in one direction.

**Blocker.** A piece on a ray. The slider reaches the first blocker, which it may capture if it is an opponent's, and nothing beyond.

**Attack table.** Attacks worked out in advance and looked up. For a slider, one entry is needed for each arrangement of blockers that changes the answer: up to 4,096 for a rook in a corner, which has 12 such squares.

**Magic bitboard.** The trick that finds the right entry of that table. Keep the blockers that matter, multiply them by a well-chosen number, the *magic*, and the top bits of the product are the index. Nobody derives the magic: it is found by trying numbers until two arrangements with different attacks never meet. In the *fancy* form, each square has a table of just the size it needs. *In lucena*, `just magics` searches them, and the tables are filled when the crate is compiled.

**PEXT.** A processor instruction that gathers chosen bits side by side, which makes the index without any magic. It belongs to the BMI2 extension, which not every x86-64 processor has, and was slow on AMD's before Zen 3. lucena does not use it, so that its speed is the same on every build.

## Finding the moves

**Pseudo-legal move.** A move that follows how the piece moves, without asking whether it leaves its own king in check. **Legal move**: one that does not. The simplest generator lists the first kind, plays each and throws away those that fail.

**Checker.** A piece that gives check. Knowing the checkers tells how to answer: capture, block, or move the king.

**Pin.** A piece is pinned when moving it off a line would open its own king to a slider behind. This *absolute* pin is a matter of rules; the *relative* pin, which would only lose a queen, is a matter of taste. A pinned piece may still move along the line of its pin; a pinned knight never can.

**Check mask, pin mask.** Sets of squares that turn those rules into an `&`. Under a single check, pieces other than the king may go only to the checker or between it and the king; a pinned piece only to the line of its pin. With both masks, a generator finds legal moves directly and never plays one to test it. *In lucena*, this is how all moves are generated, en passant aside, which is judged on the board after it.

**Double check.** Two checkers at once. No single move answers both, so only the king can move.

**Destination set.** All the squares one piece may go to, as a bitboard. A generator that stops there can count the moves without building one. *In lucena*, a `MoveList` holds destination sets, and builds each `Move` as it is walked.

**Copy-make, make and unmake.** Two ways to try a move and come back. *Copy-make* plays it on a copy of the position and drops the copy. *Make and unmake* plays it in place, and keeps enough to undo it. *In lucena*, a position is 104 bytes and is copied.

## Special moves and the end of a game

**Castling rights.** Which of the four castlings are still possible in principle, because neither the king nor that rook has moved. Whether castling is legal *now* is another question: the squares between must be empty, and the king may not leave, cross or reach an attacked square.

**En passant.** A pawn that advances two squares may be captured, on the very next move, as if it had advanced one. It is the only capture where the captured piece does not stand on the destination, and a famous source of bugs. Here White's b5 pawn may not take on c6, though it is not pinned: both pawns would leave the rank at once, and the rook would see the king.

```text
5  K P p . . . . r      8/8/8/KPp4r/8/8/8/4k3 w - c6 0 2
   a b c d e f g h
```

**En passant square.** The square the pawn passed over. Some programs write it after every two-square advance, others only when a capture there is possible, or legal: two correct FENs of one position may differ by it. *In lucena*, the first is the default, as the PGN standard has it, and the last can be asked for.

**Promotion.** A pawn reaching the last rank becomes a queen, rook, bishop or knight. One destination is then four moves, which a popcount has to remember. **Underpromotion**: any choice but the queen.

**Null move.** Passing one's turn, which the rules forbid. Engines try it while searching, and some game files hold it, written `--` or `Z0`.

**Ply.** One move by one side, a half-move. "1. e4 e5" is one move of a game and two plies. Depths are counted in plies.

**Halfmove clock.** The plies since the last capture or pawn move. At 100, a player may claim a draw, the *fifty-move rule*; at 150, the game is drawn without a claim, the *seventy-five-move rule*, unless the last move gave mate.

**Fullmove number.** The number of the move in the game, which grows after Black's.

**Checkmate, stalemate.** No legal move, in check or not: a loss in the first case, a draw in the second. Both come down to asking whether there is a legal move. *In lucena*, `has_legal_move`.

**Repetition.** The same position for the third time may be claimed as a draw, and for the fifth ends the game. It needs the history of the game, which a position does not hold, so lucena leaves it to its caller.

**Insufficient material.** So few pieces that no sequence of moves can lead to mate, such as a king and a bishop against a king.

## Testing a move generator

**Perft.** Short for *performance test*, and first of all a test of correctness. Play every legal move from a position, then every reply, down to a chosen depth, and count the lines of play that get there. From the start: 20, 400, 8,902, 197,281, 4,865,609. The counts are published, so a generator that forgets one en passant capture in a million positions gives a wrong number. *In lucena*, `just perft` checks every published count of its fixtures, about 17 billion leaves.

**Node, leaf.** A node is a position reached in such a tree, counted each time it is reached; a leaf is one at its last level.

**Bulk counting.** Counting the moves of the level before last instead of playing each. The number is the same and the time much shorter, so two perft speeds compare only if both do it, or neither.

**Divide.** Perft split by first move. When a count is wrong, comparing the split with a correct program's shows which move hides the bug; play it and start again, one level down.

**Kiwipete.** A position chosen to hold many traps at once, castlings, pins, en passant and promotions within a few plies: `r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq -`. It is position 2 of the Chess Programming Wiki's perft page, and has 48 legal moves.

**Differential test.** The same work given to two independent programs, their answers compared. It finds what neither author thought of, unless both made the same mistake.

**Fuzzing.** Feeding a program vast numbers of damaged or random inputs, guided by which parts of its code they reach, in search of one that makes it crash or hang.

## Hashing

**Zobrist hash.** A position boiled down to one number, usually 64 bits. Each pair of piece and square has a random key, and so have the castling rights, the en passant file and the side to move; the hash is the exclusive or of the keys that apply. Since `a ^ b ^ b` is `a`, playing a move takes the old key out and puts the new one in, without looking at the rest of the board. *In lucena*, `Position::zobrist` reads a hash kept up to date by each move.

**PolyGlot.** A program that gave its name to a format of opening books, and with it to a public table of Zobrist keys. Programs that use that table agree on the hashes: the starting position is `463b96181691fc9c` for all of them.

**Collision.** Two different positions with the same hash. With 64 bits it is rare by accident, and possible on purpose, since public keys let anyone build one.

**Transposition.** The same position reached by another order of moves. A hash recognises it at once, which is what a *transposition table* rests on: the memory where an engine keeps what it found about the positions it has met.

## Notations and files

**FEN** (Forsyth-Edwards Notation). A position on one line: the pieces rank by rank from the eighth, the side to move, the castling rights, the en passant square, the halfmove clock and the fullmove number. After 1. e4: `rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1`.

**EPD** (Extended Position Description). The first four fields of a FEN, then named operations, such as `bm Nf3;` for the best move. Test suites are written in it.

**SAN** (Standard Algebraic Notation). Moves as players write them: `Nf3`, `exd5`, `O-O`, `e8=Q+`. It is short because it leans on the position: reading it takes knowing which knight can go to f3.

**Disambiguation.** What SAN adds when two pieces of the same kind can reach the square: the file, else the rank, else both. With knights on b1 and f3, `Nbd2` and `Nfd2`. A pinned knight does not count, so writing SAN needs the legal moves.

**Suffix.** The `+` of a check or the `#` of a mate at the end of a SAN. It is a fact about the position *after* the move. *In lucena*, `Suffix`.

**UCI** (Universal Chess Interface). The protocol between an engine and a program that shows it, and by extension its notation for moves: two squares, and the promotion when there is one, as `g1f3` or `e7e8q`. Castling is the king's move, `e1g1`.

**PGN** (Portable Game Notation). The text format of games: tags in brackets, then the moves in SAN with their comments and variations, then the result. A file holds as many games as one likes.

**Tag, Seven Tag Roster.** A tag is a name and a value, `[White "Carlsen, Magnus"]`. The roster is the seven every game should have: Event, Site, Date, Round, White, Black and Result.

**Movetext.** All of a game that is not its tags.

**Main line, variation.** The main line is what was played. A variation is what could have been, in parentheses after the move it replaces, and may hold variations of its own.

**NAG** (Numeric Annotation Glyph). A judgement as a number: `$1` is a good move, `!`, and `$2` a poor one, `?`.

**Strict and lenient reading.** Two promises about text that bends the standard: to refuse it, or to read what it plainly means. *In lucena*, each reader of FEN, EPD and SAN has both forms, and a file checker and a file opener can each have theirs.

**Visitor.** A way to read without building the whole: the reader goes through a game and calls a method of yours for each thing it meets, and you keep what you want. *In lucena*, `edwards::Visitor`.

## Pawns and squares

These words belong to players rather than to the rules, and books differ on their edges. The definitions below are those of lucena's feature `strategy`.

**Open file, semi-open file.** A file with no pawn; a file with none of one's own, and at least one of the opponent's.

**Passed pawn.** A pawn with no opposing pawn ahead of it, on its file or the files beside it.

**Isolated pawn.** A pawn with no pawn of its side on the files beside it.

**Weak square.** A square in one's own half that none of one's pawns can guard any more, unless a capture brings one to a file beside it.

**Outpost.** A square weak for the opponent and guarded by one of one's own pawns: a fine home for a knight. lucena calls it *potential*, whatever stands on it.

## Engine words

lucena finds the moves and does not choose among them: it is no engine. Its neighbours use these words all the time.

**Engine.** A program that plays chess, or judges positions. It needs a move generator, a search and an evaluation.

**Search.** Looking ahead through the tree of moves. *Minimax* supposes each side plays its best; *alpha-beta* finds the same answer while skipping the branches that cannot change it.

**Move ordering.** Trying the promising moves first, captures above all, because alpha-beta skips more when the best move comes early. It is one reason generators offer the captures alone.

**Quiescence search.** Going on with the captures at the end of the search, so as not to judge a position in the middle of an exchange.

**Evaluation.** A number for how good a position is, often in *centipawns*, hundredths of a pawn. In an *NNUE*, a small neural network gives it, updated from move to move.

**Opening book.** Positions with the moves recommended in them, often in the PolyGlot format.

**Endgame tablebase.** Every position with few pieces, solved for good. *Syzygy* is the best-known format, up to seven pieces.

**Chess960**, or Fischer Random. Chess from one of 960 starting arrangements, with its own rules for castling. lucena covers standard chess only.

## Speed

**Hot path.** The code run so often that its speed is the program's: here generating moves, playing them, and reading notations and PGN.

**Allocation, stack, heap.** Asking the system's allocator for memory on the *heap* takes time, and a place on the *stack* next to none. *In lucena*, a list of moves lives on the stack, and the hot paths allocate nothing.

**Branch prediction.** A processor guesses which way each test will go and works ahead; a wrong guess throws that work away. Benchmarks that repeat a few positions teach it the answers, so lucena is also timed on 8,192 distinct ones.

**SIMD.** One instruction working on many values at once, such as sixteen bytes of text. A compiler can produce it from ordinary loops, which is then called *auto-vectorisation*.

**Throughput, latency.** How much is done in a second, and how long one thing takes: `docs/performance.md` gives PGN reading as the first and a move played as the second.

**Nodes per second.** The usual speed of a perft or an engine. Between programs it says little unless they count nodes the same way.

## Where to go next

[The design](design.md) shows how these pieces fit together in lucena, and [the performance page](performance.md) what they cost. Beyond, the [Chess Programming Wiki](https://www.chessprogramming.org) covers all of this in depth; the [FIDE Laws of Chess](https://handbook.fide.com/chapter/E012023) are the rules themselves.
