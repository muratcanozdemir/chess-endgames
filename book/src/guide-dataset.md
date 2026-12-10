# Building a dataset

The published site uses a **rolling window of the latest 24 months** of Lichess broadcast games
(about 740 000 games) between players **both rated 2000 or higher** (27 700 endgames; games
without a rating are left out), with positions of **up to 6 pieces**. The 6-piece WDL
tables are about 68 GiB and a hosted runner has neither the disk nor the cache space for them, so
the dataset is built on a local machine and published as a GitHub release asset.

## Publishing a new dataset

You need about 70 GB of disk for the tables, `zstd`, Node, the Rust toolchain with the
`wasm32-unknown-unknown` target and an authenticated `gh`.

```console
scripts/build-dataset.sh ~/tablebases --publish
```

It first runs `scripts/fetch-tables.sh`, which downloads any missing table and verifies all of
them (run it on its own to prepare a machine). It then downloads the 24 newest broadcast files (about 430 MB), runs the pipeline (under a minute with
the tables on an SSD; 18 MB of output, 5 MB gzipped), checks the example positions, writes
`dist/dataset.tar.gz`, uploads it and records its tag and SHA-256 in `DATASET`. The archive is
reproducible: if nothing changed, nothing is published. Commit `DATASET`:
the next Pages run downloads that asset, verifies the checksum and publishes it.

Rebuild when Lichess publishes a new month, and whenever `FEATURE_VERSION` or the data format
changes. The site no longer refreshes by itself; the weekly
`Dataset check` workflow opens an issue when a newer month is out.

The *Example positions* dropdown only lists positions that have enough games behind them (a class
of at least 30). After a rebuild, or if you change the list in `web/js/board.js`, check it against
the new data:

```console
cargo build -p endgames-wasm --profile wasm --target wasm32-unknown-unknown
node tests/presets_check.mjs data
```

## Size

With the 24-month window and the 2000 cutoff: 18 700 classes for 27 700 games; 45 % of class
entries sit in classes of 10 or more games and 25 % in classes of 30 or more; 150 of 374 piece
sets have 30 or more games. Without a cutoff there are 76 500 games and the last figure is 219 of
421. The window length is `BROADCAST_MONTHS` (default 24) and the cutoff `MIN_ELO` (default 2000)
in `scripts/build-dataset.sh`.
The big piece sets (rook and pawn endings, pawn endings) are well covered; rare piece sets are
not, and the page then widens its lookup (see [Position classes](concepts/classes.md)).
