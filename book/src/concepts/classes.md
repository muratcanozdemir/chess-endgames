# Position classes

A **class** is the set of games whose first ≤6-piece position (or first position with a smaller
number of pieces, see below) shares

1. the piece set (signature),
2. the tablebase result for the side to move (loss, draw or win; cursed wins and blessed
   losses count as draws),
3. the 9-entry coarse key (which includes side to move; see [Features](features.md)).

Chess values jump: one tempo or one square can turn a win into a draw. Clustering by plain
distance would mix positions with opposite results. Fixing the tablebase result inside the
key prevents that by construction.

Each class stores the number of games, human results `[loss, draw, win]` for the side to move,
and one example FEN. Comparing the human distribution with the tablebase result shows where
strong players lose points.

The first ≤6-piece position directly follows a capture, so `probe_wdl_after_zeroing` gives
exact WDL from WDL tables alone.

A game that plays on is filed again at the first position with each smaller number of pieces it
reaches (down to three): a rook ending that becomes king and pawn against king has an entry in
`KRPvKR` and one in `KPvK`. A smaller count is only reached by a capture, so those positions are
exact too. The class statistics are per piece set, so a game is counted once in each piece set it
visits; `distinct_games` in the manifest counts every game once.

## Levelled lookup

Even coarse classes can be small. The page therefore looks the position up at up to four levels
and uses the **first one with at least 30 games**:

| Level | Keeps classes that agree on |
|---|---|
| exact | the whole coarse key |
| race | side to move, opposition, both rule-of-square verdicts |
| stm | side to move |
| set | nothing (the whole piece set) |

The page says which level it used and how many games are behind the numbers. If no level
reaches 30 games it shows the one with the most games, flagged *few games*.
