# Charter: endgame position classes

## Status
Closed on 2026-12-10: the go/no-go test below came out no-go, and the decision holds. No further
development or dataset updates are planned. The site stays online with its last dataset.

## Objective
Classify strong players' endgames (both rated 2000 or higher; Lichess broadcasts are mostly
over-the-board but include some online events) into human-learnable position classes, compare
real game results with tablebase results per class, and serve the result as a static
GitHub Pages site (Rust core compiled to WASM).

## Scope
- Source: a rolling window of the latest 24 months of Lichess broadcast PGNs (CC BY-SA 4.0),
  built from the months up to 2026-11 (decision 2026-12-09: one month gave 1 game per class and 12 months gave
  usable statistics for the common piece sets; measured then extended to 24 months: 78 % more
  games, 22 % -> 32 % of games in classes of 30 or more, site data 1.5 -> 2.1 MB gzipped).
- Position: first position with <= 6 pieces (decision 2026-12-10, replacing <= 5). The 6-piece
  tables are 68 GiB and do not fit on CI runners, so the dataset is built locally with
  `scripts/build-dataset.sh`, published as a release asset and pinned in `DATASET`. Nothing
  generated is committed. Measured without a rating cutoff: 76,510 games, 421 piece sets, 10.6 MB gzipped.
- Rating (decision 2026-12-10): both players rated 2000 or higher; games without a rating are
  left out. This keeps 27,720 of 76,510 endgames, 374 piece sets and 5 MB gzipped.
- Smaller piece sets (decision 2026-12-09, after the example positions for king and pawn,
  bishop and knight and rook against pawn endings showed no games): a game is also filed at the
  first position with each smaller number of pieces (down to three) it reaches. Only a capture
  lowers the count, so the tablebase probe stays exact. This is measured, not assumed: the same
  51,103 games gave 42,731 extra entries, 106 -> 141 piece sets, 3.1 -> 4.1 MB gzipped, the
  largest shard unchanged. A game can therefore appear in up to four classes, one per piece
  count, never twice in the same piece set; `distinct_games` in the manifest counts it once.
- Cursed wins / blessed losses map to draws.
- Castling-rights positions are excluded; en passant is ignored.
- Classes are keyed by (piece set, tablebase result, coarse key incl. side to move); lookup
  widens in four levels until at least 30 games match.

## Feature set and version rule
`endgames-core` defines canonical form + features. `FEATURE_VERSION` is a hash of the spec;
the pipeline writes it to `manifest.json`; the browser refuses data whose version differs
from the WASM module's.

## Licensing
Code GPL-3.0-or-later (`LICENSE`; depends on GPL `shakmaty`). Data shards CC BY-SA 4.0
(`DATA_LICENSE`) with Lichess attribution. Closed reuse of this code is not possible.

## Go / no-go
The test was whether per-class human-vs-tablebase error rates differ materially.

"Differ materially" (set 2026-12-10, before the aggregate was computed; single classes had
already been seen on the page):

- **Error:** a game in which the side to move did not get the result the tablebase gives.
- **Compared:** each class of at least 30 games against all other games with the same piece set
  and tablebase result. This asks whether the class key tells us more than those two already do.
- **A class differs** if its error rate is at least 10 percentage points from that of the others
  and the 95 % Wilson interval of its own rate does not contain theirs.
- **Go** if classes that differ hold at least 20 % of the games in the compared classes.

`scripts/go_no_go.py <data dir>` computes it, along with the share that chance alone would give.

**Result (2026-12-10, dataset-2026-11-a3ebcff2): no-go.** 27 of 850 compared classes differ,
holding 2.3 % of 62,141 games (chance alone: at most 1.4 % in 100 shuffles). So the classes do
carry a signal, but a very small one: piece set and tablebase result already say almost all of
it. Overall, 6.8 % of results differ from the tablebase. Looked at afterwards, looser cutoffs
(5 points, or only classes of 100 games or more) stay between 1 % and 11 %, below 20 %.

The same test with the 2000 cutoff (dataset-2026-11-8cf850a7): also no-go, 3.2 % of 15,200 games
in 212 classes (chance: at most 1.9 %).

## Constraints
Site <= 1 GB (target <= 100 MB), one shard per piece set (~0.1-0.3 MB). No tablebases in
the browser. Pipeline runs locally, not on Actions (disk).
