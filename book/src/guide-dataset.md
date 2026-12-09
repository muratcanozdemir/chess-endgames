# Building a dataset

The published site uses a **rolling window of the last 12 months** of Lichess broadcast games
(about 400 000 games, 29 000 endgames), with positions of **up to 5 pieces**. The `Pages`
workflow builds it on every deploy and on the 3rd of each month (`schedule`), so nothing
generated is committed:

1. download the 3-4-5 piece Syzygy WDL tables (about 380 MB, cached by `actions/cache`) and
   verify their MD5 sums against the published list;
2. take the 12 newest `lichess_db_broadcast_*.pgn.zst` files from `https://database.lichess.org/broadcast/list.txt` (about 240 MB);
3. stream them through `endgames-pipeline --max-pieces 5` into `_site/data/` (about 30 s, 1.3 MB of output);
4. publish `_site/` to GitHub Pages.

## Running it locally

```console
mkdir -p tablebases && cd tablebases
# download https://tablebase.lichess.ovh/tables/standard/3-4-5-wdl/*.rtbw
cd ..
cat lichess_db_broadcast_*.pgn.zst | zstdcat | \
  cargo run --release -p endgames-pipeline -- \
    --tb tablebases --max-pieces 5 --out data \
    --source "Lichess broadcasts 2025-12 to 2026-11 (CC BY-SA 4.0)"
```

Copy `data/manifest.json` and `data/shards/` next to `index.html` under `data/` to try the site.

## Going beyond 5 pieces

6-piece WDL tables are about 68 GiB, so they cannot be built on a hosted runner. Locally,
repeat `--tb` for both directories (`--tb 3-4-5-wdl --tb 6-wdl`) and use `--max-pieces 6`.

## Is the dataset big enough?

With the 12-month window: 7 800 classes for 28 700 games; 44 % of games sit in classes of 10
or more games and 22 % in classes of 30 or more; 57 of 104 piece sets have 30 or more games.
The big piece sets (rook and pawn endings, pawn endings) are well covered; rare piece sets are
not, and the page then widens its lookup (see [Position classes](concepts/classes.md)).
