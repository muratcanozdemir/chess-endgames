# The dataset

The published site uses **24 months** of Lichess broadcast games, up to 2026-11 (about 740 000
games), between players **both rated 2000 or higher** (27 700 endgames; games without a rating
are left out), with positions of **up to 6 pieces**.

## How it was built

The 6-piece WDL tables are about 68 GiB, more than a hosted runner holds, so the dataset was
built on a local machine with `scripts/build-dataset.sh`. The script verified the tables
(`scripts/fetch-tables.sh`), downloaded the broadcast files, ran the pipeline, checked the
example positions and published the result as a GitHub release asset. `DATASET` holds that
release's tag and SHA-256; the Pages workflow downloads the asset and verifies it.

## Size

18 700 classes for 27 700 games; 45 % of class entries sit in classes of 10 or more games and
25 % in classes of 30 or more; 150 of 374 piece sets have 30 or more games. The big piece sets
(rook and pawn endings, pawn endings) are well covered; rare piece sets are not, and the page
then widens its lookup (see [Position classes](concepts/classes.md)).
