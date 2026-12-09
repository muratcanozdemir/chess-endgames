# Data format

`manifest.json`:

```json
{
  "feature_version": "1e0e7da3500cb839",
  "feature_names": ["stm", "kk_dist", "..."],
  "result_encoding": "0=loss 1=draw 2=win, side-to-move relative; ...",
  "data_license": "CC BY-SA 4.0 (derived from Lichess broadcast games)",
  "sources": ["..."],
  "shards": [{ "signature": "KPvK", "file": "shards/KPvK.json", "classes": 12, "games": 340 }]
}
```

`shards/<signature>.json`:

```json
{
  "feature_version": "1e0e7da3500cb839",
  "signature": "KPvK",
  "classes": [
    { "features": [0, 3, 1, 2, 0, 4, 0, 2, 0, 3, -1, 2, 3],
      "tb": 2, "games": 14, "human": [3, 4, 7], "example_fen": "..." }
  ]
}
```

`tb` and `human` use the side to move's point of view: 0 loss, 1 draw, 2 win. The colour swap
keeps the side-to-move *player* the same, so no further adjustment is needed.

The browser compares `feature_version` in the manifest and each shard with the WASM module's
version and refuses to show mismatched data.
