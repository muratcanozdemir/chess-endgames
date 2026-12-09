# Licensing

| Part | Licence |
|---|---|
| Code (all crates, site) | GPL-3.0-or-later (`LICENSE`) |
| Data shards | CC BY-SA 4.0 (`DATA_LICENSE`), derived from Lichess broadcast games |

The pipeline links `shakmaty` and `shakmaty-syzygy` (GPL-3.0-or-later), so the project is
GPL and its source must stay public. The data attribution: *games from Lichess broadcasts,
CC BY-SA 4.0*. Lichess standard games are CC0.

The Syzygy tables are not redistributed by this project.

## The historic library

`historic/worldchamp.pgn` holds 45 World Championship games whose scores come from PGN Mentor's
`events/WorldChamp*.pgn` files. That site says the files are "available for download, completely
free" but states no licence. This project takes only the scores (a record of the moves played)
and the header fields, no annotations, and each game keeps a `[Source]` tag naming its file; see
`historic/README.md`. The games are shown on the site, never counted in the statistics. If the
owner of a source objects, the games are removed on request.
