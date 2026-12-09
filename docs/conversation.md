https://github.com/joshuadam/chess-visualization

this may be impressive for chess beginners, but real pros know the money is on endgame. DON'T wax poetic on knowing opening moves: yes  yes you memorize them but you need your endgame engine in your head to actually pull wins at high levels. I think about using invariant coordinates + material worth+ clusters to classify a similar simulation.

I'll clone the repo and read what it actually does before I compare it with your idea.

I cloned the repo and read the README and src/tree.js. The tool works only on openings, and its design explains why your endgame version needs a different approach.

What the repo does

It builds a graph of the first 20 plies of each game. You can change this with --plies. It keeps only the 5,000 most played positions.
It identifies each node by the first four FEN fields (positionKey): pieces, side to move, castling rights and en passant. A position reached by different move orders becomes one node.
The "Your games" page uses Stockfish in the browser to rate your moves in those opening positions.

Exact-position keys work for openings because thousands of games reach the same position. In endgames, almost no exact position repeats across games, so each node would hold one game. That is the real reason you need equivalence classes, and your idea addresses that point.

Where I disagree with the premise

At elite level, opening work is no longer memorisation. Players prepare engine-checked new moves 20 or more moves deep, and many games are effectively decided in that preparation or on the clock. You are right that endgame technique turns small advantages into wins; Carlsen's grinding is the standard example. But "the money is in the endgame" is a claim about where the points come from, and nobody has measured it here. The project below can measure it.
A strong player does not run an endgame engine in their head. What they have is a limited set of known positions (Lucena, Philidor, Vancura, opposition, triangulation, key squares) and the technique to steer toward them. That is a classification skill, not a search skill, so your clustering approach is the right kind of model for it.

Problems with each part of your idea

Invariant coordinates. The symmetries depend on the pawns:
Without pawns, all 8 rotations and reflections of the board apply.
With pawns, only the a↔h mirror applies, plus the colour swap (flip the ranks, swap colours and side to move).
Castling rights block even the mirror, but they rarely remain in endgames.

Syzygy tablebases already reduce positions to one standard form this way, so copy that rule. Do not assume that moving a position along the board keeps it the same. The edge and the corner change the result: a rook's pawn often draws where another pawn wins, and the bishop-and-knight mate must happen in a corner of the bishop's colour. Use relative features instead: king-to-pawn distance in king moves, pawn rank, file type (rook's, knight's or centre pawn), the rule of the square, opposition parity and side to move.

Material worth. A single material total predicts endgame results badly:
King, bishop and rook's pawn against a lone king is a draw when the bishop does not control the promotion square.
Two knights cannot force mate against a lone king.
Bishops of opposite colours often draw even two pawns down.

Use the exact set of pieces (for example KRPvKR) as a category that splits the data first, not as a number in the feature vector.

Clusters. First decide what the clusters are for.
If you want to predict win, draw or loss, the 7-piece Syzygy tables already give the exact answer. Clustering adds nothing for prediction.
The useful target is groups of positions that a human can learn, where one plan applies to the whole group.
Chess values jump. One tempo or one square can turn a win into a draw (zugzwang, side to move). Plain distance between feature vectors will put positions with opposite results in the same cluster. To prevent this, cluster only inside groups that share the piece set, the tablebase result and the side to move. Within those groups, add tablebase information such as distance to zeroing (DTZ) and the type of the best move.
This fits your preference for deterministic checks: hand-written detectors for Philidor, Lucena, key squares and the rule of the square give labels you can check, and you can compare learned clusters against them.

The version I would build

Reuse the repo's idea, but make each node a group of similar positions instead of one exact position.

Read the Lichess broadcast database, which the repo already uses as its source (2000+ players, over-the-board games, CC BY-SA 4.0).
In each game, find the first position with 7 or fewer pieces.
Look up the position's true result in Syzygy. python-chess can read the tables, and it is a reasonable dependency for this.
Convert the position to its standard form and key it by (piece set, relative features).
For each group, compare the real game results with the tablebase results.

The result shows the endgame types where strong players lose half-points or full points. That tests your premise with data instead of opinion.

What can go wrong

The game result is not the value of the position. Time trouble, early resignations and agreed draws distort the data. Filter on clock data where the PGN has it.
Selection bias: players choose which endgames they enter, so the groups are not random samples.
Table size (my guess, not checked today): the 5-piece tables are about 1 GB, the 6-piece tables about 150 GB and the 7-piece tables about 17 TB. Build the prototype with 6 pieces or fewer, or use the rate-limited Lichess tablebase API for the 7-piece positions.

Do you want to continue with this? If yes, I will write a charter first: the objective, the feature set and the go/no-go question, which is whether the per-group error rates differ enough between groups to be worth studying.

I need this to run on GitHub pages, too, that's why I need to cluster them beforehand to find equivalent endgame positions. And of course, it won't run on JS, so I'm thinking Go or Rust on WASM.

Before I give a recommendation, I'll check three facts: the GitHub Pages limits, the licence and WASM support of the Rust chess crates, and the real size of a Go WASM binary.

The licences are checked. Next I'll measure real WASM sizes, because binary size is the main tradeoff between Go and Rust on a static site.

The 1 GB GitHub Pages limit and a JS-free runtime would rule out shipping tablebases, so precomputing offline is right. "It won't run on JS" is not quite correct, though, and that affects the design.

JavaScript stays, but only as glue

WASM cannot reach the DOM or fetch directly. A small JS file always loads the module and passes data in and out: wasm_exec.js for Go, wasm-bindgen output for Rust. The repo you sent already works this way, with Stockfish as WASM inside a JS page.

So the real question is where the chess logic lives. The good reason for WASM is not speed: once the clusters are precomputed, the browser only reduces one position to its standard form and looks up a key. The good reason is one code path. You compile the same reduction function for the offline pipeline and for the browser, so the keys match exactly. If you write it twice, once in Go or Rust and once in JS, the two versions will drift and lookups will miss without any error. This fits your preference for deterministic gates.

Architecture

offline (native binary, local or GitHub Actions)
  PGN → first position with ≤7 pieces → standard form + features (lib)
      → Syzygy result (probed natively) → cluster → shards/<piece set>.bin + manifest.json

GitHub Pages (static)
  board → FEN → wasm: standard form + features (the same lib) → key
        → fetch shards/<piece set>.bin → cluster, human result vs tablebase result

Rules for the design:

Version the feature function. Put the version hash in the manifest. If the WASM module's hash differs from the data hash, show an error. Do not show wrong clusters.
Split the data into one file per piece set, so the browser downloads only what it needs. A rough estimate: the repo's dataset has 425,573 games, and one endgame row per game at about 32 bytes gives about 14 MB raw, before compression. That fits easily.
No tablebases in the browser. Published GitHub Pages sites may be no larger than 1 GB. Deployments also time out after 10 minutes, and the soft bandwidth limit is 100 GB per month. The tablebase results exist only for positions in your dataset, computed offline. 
github pages limits
 +2
Positions not in the dataset are the weak point. You have three options:
Exact key only. A new position shows "no data". This is correct but sometimes unhelpful.
Nearest cluster centre within the piece set. Chess values jump between neighbouring positions, so this can show a confident wrong result. If you use it, show the distance and mark the answer as approximate.
Call the Lichess tablebase API from the browser for the true result. I have not checked whether it allows browser (CORS) requests, so treat this as a guess.

DECIDE: Go or Rust for the shared library

Checked by cloning the repos:

	Rust	Go
Chess rules	shakmaty, GPL-3.0-or-later, needs Rust 1.97 or newer	notnil/chess, MIT, go.mod declares Go 1.14
Syzygy probing (offline)	shakmaty-syzygy 0.26.0, GPL-3.0+. It has a Filesystem trait and an optional mmap feature	Not in the library. The only Syzygy reference is in its uci package, which passes the path to an external engine. You would need your own prober or a C prober such as Fathom (from memory, not checked)
One codebase for native and browser	Yes: the same crate compiles for native and wasm32-unknown-unknown	Yes, but the offline Syzygy step falls outside it
WASM size	Small (not measured, see below)	Standard Go WASM includes the Go runtime, so expect several MB (from memory, not measured). TinyGo is smaller but does not support all of the standard library
Licence effect	GPL applies to anything you distribute with it. This is fine for a public Pages site, but limits reuse in closed client work	MIT, no restriction
Rust gains: rules, tablebase probing and WASM all come from one author's matched crates, and the module is small.
Rust costs: GPL, and you need a very recent toolchain.
Go gains: MIT, and your usual tools.
Go costs: a larger WASM module, an older chess library, and tablebase probing you must build or wrap yourself.
A hybrid (Go offline, Rust in the browser) breaks the single code path. I would reject it.

What was blocked: I tried to build a minimal module in each language to measure real sizes. The Rust build used the crate I had just cloned from GitHub, and the safety check blocked the build because it would run that downloaded code. The size figures above therefore come from memory. If you want measured numbers, I can install shakmaty from crates.io instead of the clone, or you can approve the build.

Next step, under your process: a short charter covering the objective, scope, the feature set and its version rule, the language choice, and the decision rule for continuing or stopping. Do you want it now, and do you have a preference on the GPL question?

1 GB limit means what exactly? How big will the clusters be? Guess the number of games from Lichess API and Syzygy tables for an "after the classification" size.

I'll pull the real game counts from the Lichess database page and the Syzygy table sizes from their primary sources, then compute the size.

The 1 GB limit will not be the problem. Even a large clustering result is about 50–100 MB, under 10% of the limit. The tighter limits are the monthly bandwidth and the size of the data the build has to process. Site size depends on how many feature bins you design, not on how many games you process.

What "1 GB" means on GitHub Pages

The published site cannot exceed 1 GB. This counts the deployed output (HTML, WASM, data files), not the repository. If GitHub Actions builds and deploys the data, the data never needs to be in git. 
docs.github.com
Deployments time out after 10 minutes, and bandwidth has a soft limit of 100 GB per month. Bandwidth limits you first. For example, if each visit downloads 50 MB, you get about 2,000 visits per month. 
docs.github.com
From memory, not checked today: git rejects any single file over 100 MB on push. This matters only if you commit the data.

Source data (fetched today)

Source	Games	Compressed PGN
Lichess broadcasts (over-the-board events)	1,335,880	790 MB
Lichess standard rated games, all ratings and time controls	8,410,854,903	2.67 TB
Syzygy	Tables	WDL	DTZ	Total
3–5 pieces	145	378.1 MiB	560.9 MiB	939.0 MiB
6 pieces	365	67.8 GiB	81.4 GiB	149.2 GiB
7 pieces	1,001	8.5 TiB	8.3 TiB	16.7 TiB

Estimate. Every figure in this section is a guess unless it comes from the tables above.

These ratios are guesses: about 50% of over-the-board games reach 7 or fewer pieces, about 30% of online games do (many end earlier by resignation or timeout), and about 5% of online games have both players rated 2000 or higher.

Dataset	Endgame positions
Broadcasts	about 0.67 M
Lichess, both players 2000+	about 126 M
Lichess, all games	about 2.5 B

The site does not have to ship these positions. It ships three things:

Cluster table, one row per cluster, about 160 B per row:
cluster centre: 16 features × 2 B
counts: games, human results, tablebase results
a 3×3 table of human result against tablebase result
one example FEN

The number of clusters depends on the piece sets you keep and the clusters per piece set (the k for each):

Small: 300 piece sets × 50 clusters = 15,000 rows, about 2.4 MB.
Large: all 1,511 Syzygy piece sets × 200 = 302,200 rows, about 48 MB.
Feature-key → cluster map, which the WASM module uses for lookup. Its size is limited by the number of feature-bin combinations that actually occur, not by the number of games. At 10,000 occupied keys per piece set × 300 piece sets × 12 B (8 B key, 4 B cluster id), it is about 36 MB. Coarser bins make it smaller.
Exact-position index (optional, "this exact position occurred N times"). Its size grows with the number of games, at about 16 B per position:
Broadcasts: about 11 MB.
Lichess 2000+: about 2.0 GB. Does not fit.
Lichess, all games: about 40 GB.

Leave this index out, or build it from the broadcasts only.

Result: with items 1 and 2 split into one file per piece set, the site is about 5–85 MB, and one visit downloads one shard of about 0.1–0.3 MB.

Cost of the build pipeline

Using all Lichess games means downloading 2.67 TB of compressed PGN and doing billions of tablebase lookups. Probing 7-piece positions locally needs at least the 8.5 TiB of WDL tables. The Lichess tablebase API cannot handle billions of requests.
A practical baseline: start with the broadcasts plus local 3–6 piece WDL tables (about 68 GiB). For 7-piece positions, look up a sample through the API, or record no tablebase result for them.
Add the 2000+ Lichess games later only if the clusters from the broadcasts are too sparse. A good test: count the clusters with fewer than about 30 games.

The real risk is the feature design, not the 1 GB limit. Fine bins make the key map and the shards grow quickly. Coarse bins put positions with opposite results in one cluster. Set a fixed size target for the key map first, for example 20 MB, and choose the bin edges to fit it.

Sources:

lichess.org open database
Syzygy endgame tablebases
