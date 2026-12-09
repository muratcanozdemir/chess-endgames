# Pipeline CLI

```text
endgames-pipeline [OPTIONS] --tb <TB>
```

| Option | Default | Description |
|---|---|---|
| `--pgn <FILE\|->` | `-` | PGN input; `-` is stdin (pipe `zstdcat file.pgn.zst`). |
| `--tb <DIR>` | required | Directory with Syzygy `.rtbw` files. Repeat for several directories (`--tb ~/tb/3-4-5-wdl --tb ~/tb/6-wdl`). |
| `--out <DIR>` | `data` | Output directory (`manifest.json`, `shards/`). |
| `--max-pieces <N>` | 6 | Take the first position with at most N pieces. |
| `--min-elo <N>` | 0 | Both players must be rated at least N. |
| `--source <TEXT>` | PGN path | Attribution label stored in the manifest, e.g. `Lichess broadcasts 2026-11 (CC BY-SA 4.0)`. |
| `--require-clock` | off | Keep only games with `[%clk]` annotations. |
| `--library <PGN>` | none | Hand-picked historic games (repeatable). They go to `library.json`, never into the class statistics. The pipeline replays each one and reports any it cannot use, with the reason (illegal move, never down to the piece limit, no result, ...). Headers read: `White`, `Black`, `Event`, `Date`, `Result`, `Source` (link) and `Note`. |

Example:

```console
zstdcat lichess_db_broadcast_2026-11.pgn.zst | \
  cargo run --release -p endgames-pipeline -- --tb ~/tablebases --out data --min-elo 2000
```

Progress goes to stderr every 50 000 games, followed by statistics: games read, filtered by
Elo or clock, never reaching the piece threshold, without a result, unsupported (castling
rights), without a table, and kept.

## Why 6 pieces and not 7

Each capture removes one piece, so the first position with ≤7 pieces almost always has exactly
7. Local 7-piece tables are 16.7 TiB, so the pipeline uses ≤6.
