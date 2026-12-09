# Building a dataset

The published site uses a **rolling window of the latest 24 months** of Lichess broadcast games
(about 740 000 games, 51 000 endgames), with positions of **up to 5 pieces**. The `Pages`
workflow builds it, at most once a week (and again when the pipeline code changes or Lichess
publishes a new month; see [CI/CD](ci-cd.md)), so nothing generated is committed:

1. download the 3-4-5 piece Syzygy WDL tables (about 380 MB, cached by `actions/cache`) and
   verify their MD5 sums against the published list;
2. take the 24 newest `lichess_db_broadcast_*.pgn.zst` files from `https://database.lichess.org/broadcast/list.txt` (about 430 MB);
3. stream them through `endgames-pipeline --max-pieces 5 --library historic/worldchamp.pgn` into
   `_site/data/` (about 25 s, 14 MB of output, 4.1 MB gzipped);
4. publish `_site/` to GitHub Pages.

## Running it locally

```console
mkdir -p tablebases && cd tablebases
# download https://tablebase.lichess.ovh/tables/standard/3-4-5-wdl/*.rtbw
cd ..
cat lichess_db_broadcast_*.pgn.zst | zstdcat | \
  cargo run --release -p endgames-pipeline -- \
    --tb tablebases --max-pieces 5 --out data --library historic/worldchamp.pgn \
    --source "Lichess broadcasts 2024-12 to 2026-11 (CC BY-SA 4.0)"
```

Copy `data/manifest.json` and `data/shards/` next to `index.html` under `data/` to try the site.

The *Example positions* dropdown only lists positions that have enough games behind them (a class
of at least 30). After a rebuild, or if you change the list in `web/js/board.js`, check it against
the new data:

```console
cargo build -p endgames-wasm --profile wasm --target wasm32-unknown-unknown
node tests/presets_check.mjs data
```

## Going beyond 5 pieces

6-piece WDL tables are about 68 GiB, so they cannot be built on a hosted runner. Locally,
repeat `--tb` for both directories (`--tb 3-4-5-wdl --tb 6-wdl`) and use `--max-pieces 6`.

## Is the dataset big enough?

With the 24-month window: 10 150 classes for 51 100 games; 57 % of games sit in classes of 10
or more games and 32 % in classes of 30 or more; 64 of 106 piece sets have 30 or more games.
(The 12-month window gave 28 700 games, 44 % and 22 %.) The window length is the
`BROADCAST_MONTHS` setting at the top of `.github/workflows/pages.yml`.
The big piece sets (rook and pawn endings, pawn endings) are well covered; rare piece sets are
not, and the page then widens its lookup (see [Position classes](concepts/classes.md)).
