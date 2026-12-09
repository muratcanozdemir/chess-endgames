# Charter: endgame position classes

## Objective
Classify strong over-the-board endgames into human-learnable position classes, compare
real game results with tablebase results per class, and serve the result as a static
GitHub Pages site (Rust core compiled to WASM).

## Scope
- Source: a rolling window of the latest 24 months of Lichess broadcast PGNs (CC BY-SA 4.0),
  rebuilt monthly (decision 2026-12-09: one month gave 1 game per class and 12 months gave
  usable statistics for the common piece sets; measured then extended to 24 months: 78 % more
  games, 22 % -> 32 % of games in classes of 30 or more, site data 1.5 -> 2.1 MB gzipped). Lichess 2000+ games (CC0) only if the classes prove too sparse.
- Position: first position with <= 5 pieces (decision 2026-12-09: the 6-piece tables are
  68 GiB and do not fit on CI runners). The 3-4-5 WDL tables (~380 MB) are downloaded and
  verified inside the workflow, so the whole dataset builds in CI and nothing is committed.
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
After clustering the broadcasts: if fewer than half of positions fall in clusters with
>= 30 games, add Lichess 2000+ data. Continue only if per-class human-vs-tablebase error
rates differ materially (to be set as a numeric threshold before analysis). Otherwise stop.

## Constraints
Site <= 1 GB (target <= 100 MB), one shard per piece set (~0.1-0.3 MB). No tablebases in
the browser. Pipeline runs locally, not on Actions (disk).
