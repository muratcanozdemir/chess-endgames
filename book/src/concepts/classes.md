# Position classes

A **class** is the set of games whose first ≤6-piece position shares

1. the piece set (signature),
2. the tablebase result for the side to move (loss, draw or win; cursed wins and blessed
   losses count as draws),
3. the 13-feature vector (which includes side to move).

Chess values jump: one tempo or one square can turn a win into a draw. Clustering by plain
distance would mix positions with opposite results. Fixing the tablebase result inside the
key prevents that by construction.

Each class stores the number of games, human results `[loss, draw, win]` for the side to move,
and one example FEN. Comparing the human distribution with the tablebase result shows where
strong players lose points.

The first ≤6-piece position directly follows a capture, so `probe_wdl_after_zeroing` gives
exact WDL from WDL tables alone.
