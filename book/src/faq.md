# Limitations and FAQ

**Is the game result the value of the position?** No. Time trouble, early resignations and
agreed draws distort results. Use `--require-clock` and compare classes, not single games.

**Selection bias.** Players choose which endgames to enter, so classes are not random samples.

**Positions outside the dataset.** The page shows "no data" rather than the nearest class,
because chess values jump between neighbouring positions.

**Cursed wins and blessed losses** are counted as draws.

**Why not 7-piece positions?** See [Pipeline CLI](reference/pipeline-cli.md).

**Why does the first position with ≤6 pieces matter?** It is where the endgame starts; later
positions reflect play inside it. A game that plays on is also filed at the first position with
each smaller number of pieces, so king and pawn endings and other small piece sets have games
too. Those are classes of their own: the same game can count once per piece count, never twice in
one piece set.
