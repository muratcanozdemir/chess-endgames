# Historic games

`worldchamp.pgn` holds the World Championship games that reach a position with at most five
pieces, the range of the 3-4-5 piece Syzygy tables. They are shown in the site's *From chess
history* section and are never counted in the class statistics (a hand-picked list is not a
sample).

## Where they come from

Game scores come from the files `events/WorldChamp*.pgn` published by PGN Mentor
(<https://pgnmentor.com/files.html>, "available for download, completely free"). The site states
no licence for them. A game score is a record of moves played, a fact; this repository takes only
the scores and the header fields, no annotations or variations, and every game keeps a
`[Source]` tag with the file it was taken from. If the owner of a source objects, the games are
removed on request.

## How the list was made (to repeat it)

1. Download every `events/WorldChamp*.pgn` (1886-2024, 1,031 games).
2. Run them all through the pipeline with `--library`; it replays each game, refuses any game
   with an illegal move, and keeps those that get down to five pieces. In this run 45 of 1,031
   did; none were illegal.
3. Keep exactly those games, with `[Source]` (the file) and `[Note]` (match and round) added.

`endgames-pipeline --library historic/worldchamp.pgn` reads this file during the site build.
