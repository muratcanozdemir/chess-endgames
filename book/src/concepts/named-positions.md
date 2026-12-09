# Named positions

Classes group positions by geometry. Players know some positions by name, so core also
recognises three textbook rook endings, written in `core/src/patterns.rs`:

| Name | Textbook result for the side with the pawn | Where the definition comes from |
|---|---|---|
| Lucena | win | the Wikipedia article on the [Lucena position] |
| Philidor | draw | the article on the [Philidor position] |
| Vančura | draw | the article on [rook and pawn versus rook], read from a summary of it |

[Lucena position]: https://en.wikipedia.org/wiki/Lucena_position
[Philidor position]: https://en.wikipedia.org/wiki/Philidor_position
[rook and pawn versus rook]: https://en.wikipedia.org/wiki/Rook_and_pawn_versus_rook

Only positions with exactly a king, a rook and a pawn against a king and a rook can match. The
definitions are exact, so a position that is merely *near* a textbook position does not match.
The Vančura definition is the narrowest and the least certain; the tablebase check below is what
vouches for it.

## Checked against the tablebase

Each named position has a known verdict. The pipeline replays every kept game from the point the
endgame began, and the first time a game reaches a named position it probes the tablebase there
and records what really happened. The manifest then states how often the tablebase gives the
textbook result (`tb_agreement`). A wrong detector shows up as a low number, so the figure is
published next to the statistics instead of being taken on trust. On the data this was built from
(24 months of broadcasts) the agreement was 97% for Lucena (177 games), 99.7% for Philidor
(737 games) and 100% for Vančura (21 games).

Positions that do not directly follow a capture or a pawn move cannot always be answered from WDL
tables alone. The tables report such cases as ambiguous, and the pipeline skips them instead of
guessing, so those games are simply not counted for that position.

## What the page shows

When the board holds a named position, the result panel names it, says what the textbook promises
and shows how real games from that position went. The browse view lists each named position with
real examples that can be loaded on the board. Results are from the point of view of the side with
the pawn.

Named positions are extra information: they are not part of the class key and do not change the
feature version.
