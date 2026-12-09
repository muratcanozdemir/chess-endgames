# Building a dataset

1. Download WDL tables (`3-4-5-wdl`, `6-wdl`, about 68 GiB) into one directory.
2. Download Lichess broadcast PGNs from <https://database.lichess.org/> (CC BY-SA 4.0).
3. Run the pipeline (see [Pipeline CLI](reference/pipeline-cli.md)).
4. Copy `data/manifest.json` and `data/shards/` to `site-data/` in the repository.
5. Push; the Pages workflow publishes them under `/data/`.

Run the pipeline locally: GitHub-hosted runners do not have the disk for the tables.

## Is the dataset big enough?

Count classes with fewer than about 30 games. If most positions sit in such classes, add
more months or the CC0 Lichess standard games filtered to `--min-elo 2000`.
