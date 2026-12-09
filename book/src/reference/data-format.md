# Data format

`manifest.json`:

```json
{
  "feature_version": "c914391ab062df27",
  "max_pieces": 5,
  "coarse_names": ["stm", "opposition", "w_pawn_square", "..."],
  "result_encoding": "0=loss 1=draw 2=win, side-to-move relative; ...",
  "data_license": "CC BY-SA 4.0 (derived from Lichess broadcast games)",
  "sources": ["..."],
  "shards": [{ "signature": "KPvK", "file": "shards/KPvK.json", "classes": 12, "games": 340 }]
}
```

`shards/<signature>.json`:

```json
{
  "feature_version": "c914391ab062df27",
  "signature": "KPvK",
  "classes": [
    { "coarse": [0, 1, 2, 0, 1, 0, 2, 0, 1],
      "tb": 2, "games": 14, "human": [3, 4, 7], "flagged": 2, "example_fen": "..." }
  ]
}
```

`tb` and `human` use the side to move's point of view: 0 loss, 1 draw, 2 win. The colour swap
keeps the side-to-move *player* the same, so no further adjustment is needed.

`flagged` counts games in which a move after entering the endgame carries a `?` or `??`
annotation. `coarse` is the 9-entry key described under [Features](../concepts/features.md).

The browser compares `feature_version` in the manifest and each shard with the WASM module's
version and refuses to show mismatched data.
