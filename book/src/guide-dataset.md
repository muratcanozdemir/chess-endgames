# Building a dataset

The published site tracks **only the latest month** of Lichess broadcast games, with positions
of **up to 5 pieces**. The `Pages` workflow builds it on every deploy and on the 3rd of each
month (`schedule`), so nothing generated is committed:

1. download the 3-4-5 piece Syzygy WDL tables (about 380 MB, cached by `actions/cache`) and
   verify their MD5 sums against the published list;
2. find the newest `lichess_db_broadcast_*.pgn.zst` in `https://database.lichess.org/broadcast/list.txt`;
3. stream it through `endgames-pipeline --max-pieces 5` into `_site/data/`;
4. publish `_site/` to GitHub Pages.

## Running it locally

```console
mkdir -p tablebases && cd tablebases
# download https://tablebase.lichess.ovh/tables/standard/3-4-5-wdl/*.rtbw
cd ..
curl -sSfL https://database.lichess.org/broadcast/lichess_db_broadcast_2026-11.pgn.zst | zstdcat | \
  cargo run --release -p endgames-pipeline -- \
    --tb tablebases --max-pieces 5 --out data \
    --source "Lichess broadcasts 2026-11 (CC BY-SA 4.0)"
```

Copy `data/manifest.json` and `data/shards/` next to `index.html` under `data/` to try the site.

## Going beyond 5 pieces

6-piece WDL tables are about 68 GiB, so they cannot be built on a hosted runner. Locally,
repeat `--tb` for both directories (`--tb 3-4-5-wdl --tb 6-wdl`, supported since the multiple
`--tb` change) and use `--max-pieces 6`.

## Is the dataset big enough?

One month of broadcasts gives a few thousand endgames, so many classes are small. The page
says so by falling back to piece-set-wide results (same side to move) when a class is empty.
