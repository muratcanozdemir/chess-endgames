# Data format

`manifest.json`:

```json
{
  "format": 2,
  "feature_version": "c914391ab062df27",
  "max_pieces": 5,
  "coarse_names": ["stm", "opposition", "w_pawn_square", "..."],
  "result_encoding": "0=loss 1=draw 2=win, side-to-move relative; ...",
  "data_license": "CC BY-SA 4.0 (derived from Lichess broadcast games)",
  "sources": ["..."],
  "shards": [{
    "signature": "KPvK", "file": "shards/KPvK.json", "classes": 12, "games": 340,
    "example_fen": "...", "tb_score": 0.71, "human_score": 0.68, "flagged": 9
  }]
}
```

The manifest also has a `patterns` list (optional for readers; older data has none), one entry
per named position (`lucena`, `philidor`, `vancura`), counted from the point of view of the side
with the pawn:

```json
{ "name": "lucena", "expected": 2, "tb_agreement": 0.981, "games": 103,
  "tb": [0, 2, 101], "human": [0, 3, 100], "flagged": 5,
  "examples": [{ "url": "...", "fen": "...", "human": 1, "tb": 2, "entry": 97, "...": "..." }] }
```

`expected` is the textbook result (0 loss, 1 draw, 2 win). `tb` and `human` count `[loss, draw,
win]`. An example's `fen` is the position where the game first reached the pattern, `entry` the
plies played before it, and its `human` and `tb` are for the side to move in `fen`, like class
examples. See [Named positions](../concepts/named-positions.md).

`format` is the layout version of the data (2 = coarse classes with example games). The page
refuses a `format` it does not know. Per piece set, `example_fen` is the position of its largest
class (used for the thumbnail), `tb_score` is the average score (loss 0, draw 0.5, win 1) the
tablebase promised the side to move, and `human_score` is the average score that side actually
got. The gap between them is how many points players gave away on average.

`shards/<signature>.json`:

```json
{
  "feature_version": "c914391ab062df27",
  "signature": "KPvK",
  "classes": [
    { "coarse": [0, 1, 2, 0, 1, 0, 2, 0, 1],
      "tb": 2, "games": 14, "human": [3, 4, 7], "flagged": 2, "example_fen": "...",
      "examples": [{
        "url": "https://lichess.org/broadcast/...", "white": "...", "black": "...",
        "event": "...", "fen": "...", "human": 1, "entry": 127, "flagged": true,
        "moves": "64. Rd8 Kg7 65. Rd7+?! {Inaccuracy. Rd1 was best.} Kf6 0-1"
      }] }
  ]
}
```

`tb` and `human` use the side to move's point of view: 0 loss, 1 draw, 2 win. The colour swap
keeps the side-to-move *player* the same, so no further adjustment is needed.

`flagged` counts games in which a move after entering the endgame carries a `?` or `??`
annotation. `coarse` is the 9-entry key described under [Features](../concepts/features.md).

## Example games

Each class keeps up to three real games (`examples`). `fen` is the position where the endgame
began, `human` is how the side to move in that position scored (0 loss, 1 draw, 2 win), `entry`
is the number of plies played before it, and `flagged` says a `?` or `??` move was marked later.
`moves` (optional; older data has none) is the rest of the game from `fen` to its end in move
notation, with move numbers, annotation glyphs, the result, and the plain commentary in braces
(for Lichess broadcasts, mostly its engine notes such as "Mistake. Rd1 was best."). The
`[%clk ...]` and `[%eval ...]` tags inside comments are left out. The page shows it behind a
"Hint" when a game is loaded, so the outcome is not given away.
The pipeline keeps the most instructive games first: those where the player scored differently
from the tablebase, then those with a marked mistake. Ties are broken on the game URL and the
position, so the choice does not depend on the order of the input.

Player names, the tournament name and the game link are copied from the broadcast headers, which
Lichess publishes for public tournaments under CC BY-SA 4.0. Nothing else about a player is
stored.

## Historic library

If the pipeline was given `--library`, the manifest has `"library": {"file": "library.json",
"games": 45}` and `library.json` holds `{"feature_version": ..., "games": [...]}`, oldest first.
Each game has the fields of an example (`white`, `black`, `event`, `url`, `fen`, `human`, `entry`,
`flagged`, `moves`) plus `signature` and `coarse` (its class), `tb` (the tablebase result for the
side to move in `fen`), `date` (the PGN date, often only the year is known: `1927.??.??`) and an
optional `note`. These games are **not** counted in any class: `games`, `human` and the example
lists of the shards never include them, because a hand-picked list is not a sample. The page shows
them in the *Historical games* tab. Like `moves` and `patterns`, the file is optional and does not change
`format`.

`later: true` marks an entry of a game for a position with fewer pieces than the game's first
library entry (a rook ending that reaches king and pawn against king has one). The page uses these to
offer historic games for the smaller piece sets and does not list them on their own.

The manifest's `distinct_games` counts every game once; a game that plays on into fewer pieces is
filed in a class of each piece count it visits, so the shards' `games` add up to more.

The browser compares `feature_version` in the manifest and each shard with the WASM module's
version and refuses to show mismatched data.
