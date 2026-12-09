# Features

Material totals predict endgames badly (a rook's pawn with the wrong bishop is a draw; two
knights cannot mate). So the piece set is a *category* that splits data first, and features
are **relative** quantities that survive translation across the board, not coordinates.

Version 1 has 13 discrete features:

| # | Name | Meaning |
|---|---|---|
| 0 | `stm` | side to move in the canonical orientation (0 White, 1 Black) |
| 1 | `kk_dist` | king distance (king moves) |
| 2 | `opposition_parity` | both file and rank differences even |
| 3–4 | `w_adv_rank`, `b_adv_rank` | rank of the most advanced pawn from its own side (0 = none) |
| 5–6 | `w_file_type`, `b_file_type` | 1 rook, 2 knight, 3 bishop, 4 centre pawn (0 = none) |
| 7–8 | `w_pawn_square`, `b_pawn_square` | rule of the square: 0 no pawn, 1 pawn runs, 2 king catches |
| 9–10 | `wk_to_w_pawn`, `bk_to_b_pawn` | own king to own most advanced pawn (−1 = none) |
| 11–12 | `wk_edge`, `bk_edge` | distance of each king to the nearest board edge |

## Versioning

`FEATURE_VERSION` is an FNV-1a hash of the specification string in
`core/src/features.rs`. Change the meaning of any feature → change the spec string → the
version changes → old data is refused by the browser. A unit test pins the current value so
changes are deliberate.

## Fine features and the coarse class key

The 13 features above describe a position almost uniquely. With a few thousand games nearly
every distinct feature vector held a single game, which gives no statistics. Classes are
therefore keyed by a **coarse key** of 9 banded values (`endgames_core::coarse`):

| # | Entry | Values |
|---|---|---|
| 0 | `stm` | side to move (canonical orientation) |
| 1 | `opposition` | parity of the king offsets |
| 2–3 | `w_pawn_square`, `b_pawn_square` | rule of the square: 0 no pawn, 1 runs, 2 caught |
| 4–5 | `w_adv_band`, `b_adv_band` | most advanced pawn: 0 none, 1 = ranks 1–2, 2 = 3–4, 3 = 5–6 |
| 6–7 | `w_file`, `b_file` | 0 none, 1 rook pawn, 2 other pawn |
| 8 | `kk_band` | king distance: 0 = at most 2, 1 = 3–4, 2 = 5 or more |

The fine features are still computed (and returned by the WASM module) but shards store only
the coarse key. The band edges are part of the version hash.

## Explaining a position on the board

The class key looks at a position through the canonical form, which may flip the board and swap
the colours. To draw something on the board the user actually set up, core also offers
`explain`, which applies the same helpers (the rule of the square, king distance, opposition
parity) to the position exactly as given. The WASM module returns it next to the class key, and
the page paints it:

- blue dots: the path of the most advanced pawn of each colour to its promotion square;
- a shaded zone: every square within `reach` king steps of the promotion square, where the
  defending king catches the pawn (the zone turns red when the defending king stands inside it,
  and `reach` includes the extra step the defender gets when it is on move);
- a gold outline on the promotion square, and a dashed line between the kings with their distance.

The rule of the square holds for king against pawn. With other pieces on the board the page says
that the other pieces can change the verdict. `explain` is not part of the class key and does
not change the feature version.

The headline at the top of the result is the average score the tablebase promised the side to
move over the matched games, minus the average score those games actually got, in points per 100
games (a win is 1 point, a draw one half). A gap of one or two points is shown without emphasis.
