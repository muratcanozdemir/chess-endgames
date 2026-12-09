# Canonical form

Two positions are the same *up to symmetry* if one can be turned into the other without
changing the result. We use exactly the symmetries Syzygy tablebases use:

| Situation | Symmetries applied |
|---|---|
| No pawns | all 8 board symmetries (rotations and reflections) |
| Pawns present | only the a↔h mirror |
| Always | colour swap: flip ranks, swap colours, swap side to move |

Castling rights make the mirror invalid and almost never survive into endgames, so
positions with castling rights are **rejected**. The en-passant square is ignored.

`canonicalize` generates every allowed image of a position and keeps the one with the
smallest key (side to move, then the 64 square codes). The colour swap is pre-decided by
material: the side with more material (compared as counts of Q, R, B, N, P) becomes White; if
equal, both orientations compete.

Do **not** treat a vertical flip as a symmetry when pawns exist: pawns move in one direction.
This is covered by a unit test.

The *signature* names the piece set, e.g. `KRPvKR`.
