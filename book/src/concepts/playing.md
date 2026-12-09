# Playing a position

The board on the page can be switched from **Set up** to **Play**. In Play mode the pieces move by
the rules of chess, you play both sides, and the statistics beside the board follow the position
after every move. A real game loaded from the lists can be played on from where it was found; its
**Hint** then shows how the real game went from the position you started in.

## The rules

They are in `core/src/rules.rs` and run in the browser through the WASM module (`legal`, see the
[WASM interface](../reference/wasm.md)):

* every piece moves as usual, and a move that leaves the own king attacked is not allowed;
* a position with the king in check must be answered; no legal move is checkmate when in check and
  stalemate otherwise;
* a pawn reaching the last rank becomes a queen, rook, bishop or knight (the page asks which);
* en passant is offered only right after the double step, and only when the capture is legal;
* draws: bare kings, a lone minor piece, or bishops all on one colour (neither side can mate); 50 moves
  without a capture or a pawn move; the same position three times.

There is no castling: positions that still have castling rights are not accepted anywhere in the
project, and with five pieces or fewer it hardly arises. The page counts repetitions itself, because
that needs the history; everything else comes from the position and the move clock in its FEN.

## How it is checked

The rules are written by hand, so they are tested against `shakmaty`, which the pipeline already
uses. `pipeline/tests/rules_vs_shakmaty.rs` plays random games from many starting positions (pawns
about to promote, en passant chances, queens and rooks against bare kings, bishops and knights)
and, at every position, requires the same legal moves, the same notation (including disambiguation,
promotion, check and mate marks), the same FEN afterwards and the same checkmate and stalemate
verdicts. It covers about 30,000 positions, with hundreds of promotions and several en passant
captures, mates and stalemates.

The class a position belongs to does not depend on any of this: `FEATURE_VERSION` is unchanged.
