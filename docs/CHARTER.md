# Charter: endgame position classes

## Objective
Classify strong over-the-board endgames into human-learnable position classes, compare
real game results with tablebase results per class, and serve the result as a static
GitHub Pages site (Rust core compiled to WASM).

## Scope
- Source: Lichess broadcast PGNs (CC BY-SA 4.0). Lichess 2000+ games (CC0) only if sparse.
- Position: first position with <= 6 pieces (a first-<=7 rule almost always lands on exactly
  7 pieces, which we cannot probe locally). Local Syzygy WDL, 3-6 pieces (~68 GiB), offline.
- Cursed wins / blessed losses map to draws.
- Castling-rights positions are excluded; en passant is ignored.
- Cluster only inside (piece set, tablebase result, side to move).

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
