// Run: node tests/wasm_smoke.mjs  (after building the wasm; path via WASM env or default)
import { readFileSync } from "node:fs";
import assert from "node:assert/strict";
import { loadEngine } from "../web/js/engine.js";
import { boardFromFen, fenFromBoard, describe, place, move, canPlace, problem, pieceSrc, PRESETS } from "../web/js/board.js";
import { miniBoardHtml } from "../web/js/mini.js";
import {
  PATTERN_INFO, patternStat, movesHtml, describeClass, compareGame, exampleGames, entryMove, gameTitle, gameYear, sourceLink, historyMatches, pct, headline, headlineText, wilson, rangeText, overlayModel, explainLines,
} from "../web/js/insight.js";
import { newGame, current, movesFrom, play, undo, occurrences, outcome, notation, sideToMove, uciOf, squareUci, positionCommand, moveFromUci } from "../web/js/play.js";
import { LEVELS, usableMove } from "../web/js/opponent.js";
import { TABS, nextTab, tabFromHash } from "../web/js/tabs.js";
import { levelledLookup, byTablebase, checkVersion, MIN_GAMES } from "../web/js/lookup.js";

const wasm = readFileSync(process.env.WASM ?? "target/wasm32-unknown-unknown/wasm/endgames_wasm.wasm");
const e = await loadEngine(wasm);

const a = e.analyze("8/5k2/8/8/3K4/8/4P3/8 w - - 0 1");
const b = e.analyze("8/2k5/8/8/4K3/8/3P4/8 w - - 0 1"); // a<->h mirror
assert.equal(a.ok, true);
assert.equal(a.signature, "KPvK");
const { explain: ea, patterns: pa, ...ca } = a;
const { explain: eb, patterns: pb, ...cb } = b;
assert.deepEqual(ca, cb); // the class does not depend on the mirror image
assert.notDeepEqual(ea, eb); // the overlay facts do
assert.deepEqual(ea.pawns.map((p) => p.sq), [12]); // e2
assert.deepEqual(eb.pawns.map((p) => p.sq), [11]); // d2
assert.equal(e.analyze("garbage").ok, false);
assert.equal(e.analyze("r3k3/8/8/8/8/8/8/4K3 w q - 0 1").ok, false);

assert.throws(() => checkVersion(a.version, "0000000000000000"));
checkVersion(a.version, a.version);
// coarse key comes from the module and has the 9 documented entries
assert.equal(a.coarse.length, 9);
assert.equal(typeof a.swapped, "boolean");
assert.equal(e.analyze("8/4p3/8/3k4/8/8/5K2/8 b - - 0 1").swapped, true); // black has the pawn

// levelled lookup: exact class if big enough, otherwise progressively wider
const K = (c, tb, games, human) => ({ coarse: c, tb, games, human, flagged: 0, example_fen: "x" });
const me = [0, 1, 2, 2, 1, 0, 2, 0, 1];
const shardA = { classes: [K(me, 2, MIN_GAMES, [1, 2, 27]), K([1, 1, 2, 2, 1, 0, 2, 0, 1], 0, 5, [5, 0, 0])] };
let r = levelledLookup(shardA, me);
assert.equal(r.level.id, "exact");
assert.equal(r.thin, false);
assert.equal(r.rows.length, 1); // only the matching class, not the other stm
// exact class too small: widen to same stm + opposition + verdicts
const near = [0, 1, 2, 2, 3, 0, 1, 0, 2]; // differs from `me` on rank band / file / kk, agrees on keys 0-3
const shardB = { classes: [K(me, 2, 5, [0, 0, 5]), K(near, 1, 40, [2, 30, 8])] };
r = levelledLookup(shardB, me);
assert.equal(r.level.id, "race");
assert.equal(r.games, 45);
assert.deepEqual(r.rows.map((x) => x.tablebase).sort(), ["draw", "win"]);
// nothing reaches the threshold: widest level, flagged thin
const shardC = { classes: [K(me, 2, 4, [0, 0, 4]), K([1, 0, 0, 0, 0, 0, 0, 0, 0], 0, 3, [3, 0, 0])] };
r = levelledLookup(shardC, me);
assert.equal(r.thin, true);
assert.equal(r.level.id, "set");
assert.equal(r.games, 7);
assert.equal(levelledLookup({ classes: [] }, me), null);
assert.deepEqual(byTablebase([K(me, 2, 3, [0, 1, 2]), K(me, 2, 2, [1, 0, 1])]).map((x) => [x.tablebase, x.games, x.losses, x.draws, x.wins]), [["win", 5, 1, 1, 3]]);
// board logic
for (const p of PRESETS) {
  const { board, stm } = boardFromFen(p.fen);
  assert.equal(fenFromBoard(board, stm), p.fen.split(" ").slice(0, 2).join(" ") + " - - 0 1", p.name);
  assert.equal(problem(board), null, p.name);
  assert.equal(e.analyze(fenFromBoard(board, stm)).ok, true, p.name);
}
// every preset has a group, and no two presets are the same position or have the same name
assert.ok(PRESETS.length >= 20 && PRESETS.every((p) => p.group && p.name && p.fen));
assert.equal(new Set(PRESETS.map((p) => p.fen.split(" ").slice(0, 2).join(" "))).size, PRESETS.length);
assert.equal(new Set(PRESETS.map((p) => p.name)).size, PRESETS.length);
assert.deepEqual([...new Set(PRESETS.map((p) => p.group))].length, 3);
assert.equal(describe("KRPvKR"), "Rook + pawn vs rook");
assert.equal(describe("KPvK"), "Pawn vs king");
assert.equal(describe("KBNvK"), "Bishop + knight vs king");
assert.equal(describe("KRvKP"), "Rook vs pawn");
assert.equal(canPlace("P", 3), false); // a pawn on rank 1
assert.equal(canPlace("p", 60), false); // a pawn on rank 8
let bd = boardFromFen("8/8/8/8/8/8/8/K6k w").board;
bd = place(bd, 10, "K");
assert.equal(bd[0], null); // second white king replaces the first
assert.equal(move(bd, 10, 18)[18], "K");

// pieces, thumbnails
assert.equal(pieceSrc("K"), "pieces/wK.svg");
assert.equal(pieceSrc("n"), "pieces/bN.svg");
for (const f of ["wK","wQ","wR","wB","wN","wP","bK","bQ","bR","bB","bN","bP"]) {
  assert.ok(readFileSync(`web/pieces/${f}.svg`, "utf8").includes("<svg"), f);
}
const mini = miniBoardHtml("8/5k2/8/8/3K4/8/4P3/8 w - - 0 1");
assert.equal((mini.match(/<i /g) ?? []).length, 64);
assert.equal((mini.match(/<img /g) ?? []).length, 3);
assert.ok(miniBoardHtml("nonsense").includes("mini-bad"));

// class description and game-vs-class comparison
const tags = describeClass([0, 1, 1, 0, 3, 0, 1, 0, 0], "KRPvKR");
assert.ok(tags[0].startsWith("stronger side to move") && tags.some((t) => t.includes("rook pawn")));
assert.ok(describeClass([1, 0, 0, 0, 0, 0, 0, 0, 2], "KRvKR")[0].startsWith("second side"));
const row = { games: 40, losses: 2, draws: 8, wins: 30 };
let cmp = compareGame({ human: 1 }, 2, row);
assert.equal(cmp.kind, "dropped points");
assert.equal(cmp.same.n, 8);
assert.equal(pct(cmp.same.share), "20%");
assert.equal(compareGame({ human: 2 }, 2, row).kind, "as the tablebase predicts");
assert.equal(compareGame({ human: 2 }, 1, row).kind, "gained points");
assert.equal(compareGame({ human: 1 }, 2, undefined).same, null);

// the list of real games puts deviations from the tablebase first, deterministically
const ex = (url, human, flagged = false) => ({ url, human, flagged, fen: "f", entry: 9 });
const cls = [
  { tb: 2, games: 5, examples: [ex("b", 2), ex("a", 2, true)] },
  { tb: 2, games: 5, examples: [ex("d", 1), ex("c", 0, true)] },
];
assert.deepEqual(exampleGames(cls).map((g) => g.ex.url), ["c", "d", "a", "b"]);
assert.deepEqual(exampleGames([...cls].reverse()).map((g) => g.ex.url), ["c", "d", "a", "b"]);
assert.equal(exampleGames(cls, 2).length, 2);
assert.equal(entryMove({ entry: 127 }), 64);
assert.equal(gameTitle({ white: "A", black: "B", event: "Open" }), "A \u2013 B (Open)");


// headline: points given away against the tablebase
const hc = [
  { tb: 2, games: 40, human: [2, 3, 35] },
  { tb: 1, games: 10, human: [1, 7, 2] },
];
const hl = headline(hc);
assert.equal(hl.n, 50);
assert.equal(pct(hl.promised), "90%");
assert.equal(pct(hl.got), "84%");
assert.equal(headlineText(hl).big, "\u22126");
// six points in fifty games is within the noise; the same shares in five hundred are not
assert.equal(headlineText(hl).tone, "even");
assert.equal(headlineText(headline(hc.map((c) => ({ tb: c.tb, games: 10 * c.games, human: c.human.map((k) => 10 * k) })))).tone, "lost");
// the interval narrows with more games and stays inside 0..1
const [lo, hi] = wilson(15, 30);
assert.ok(Math.abs(lo - 0.332) < 0.001 && Math.abs(hi - 0.668) < 0.001);
assert.equal(wilson(0, 10)[0], 0);
assert.equal(wilson(10, 10)[1], 1);
assert.equal(rangeText(0, 0, 0), "");
assert.ok(headline([{ tb: 1, games: 3, human: [0, 3, 0] }]).margin > 0.2); // three alike prove little
// one or two points is noise, not a story
assert.equal(headlineText({ n: 57, promised: 0.85, got: 0.84, gap: -0.0107 }).tone, "even");
assert.equal(headlineText({ n: 57, promised: 0.85, got: 0.84, gap: -0.0107 }).big, "\u22121");
assert.equal(headline([]), null);
assert.equal(headlineText(headline([{ tb: 1, games: 10, human: [0, 10, 0] }])).tone, "even");
const gain = headlineText(headline([{ tb: 1, games: 10, human: [0, 4, 6] }]));
assert.equal(gain.tone, "gained");
assert.equal(gain.big, "+30"); // promised 0.5, got (4 x 0.5 + 6) / 10 = 0.8

// overlays: geometry comes from the module's explain data
const caught = e.analyze("7k/8/8/4P3/8/8/8/K7 w - - 0 1").explain; // white pawn e5, black king inside the square
assert.equal(caught.pawns[0].caught, true);
const om = overlayModel(caught, false);
assert.deepEqual([...om.marks.keys()].filter((k) => om.marks.get(k).includes("path")).sort((x, y) => x - y), [44, 52]); // e6, e7; e8 is the promotion square
assert.ok(om.marks.get(60).includes("promo") && !om.marks.get(60).includes("path"));
assert.equal([...om.marks.values()].filter((m) => m.includes("zone-caught")).length, 28); // 7 files x 4 ranks
assert.deepEqual([om.line.x1, om.line.y1, om.line.x2, om.line.y2, om.line.label], [0.5, 7.5, 7.5, 0.5, "7"]);
const omf = overlayModel(caught, true); // board turned over: the same facts, mirrored on screen
assert.deepEqual([omf.line.x1, omf.line.y1], [7.5, 0.5]);
const runs = e.analyze("8/8/8/4P3/7k/8/8/K7 w - - 0 1").explain; // king outside: the pawn runs
assert.ok([...overlayModel(runs).marks.values()].some((m) => m.includes("zone")));
assert.ok(![...overlayModel(runs).marks.values()].some((m) => m.includes("zone-caught")));
const lines = explainLines(caught, false);
assert.ok(lines[0].includes("e5") && lines[0].includes("e8") && lines[0].includes("inside the shaded square"), lines[0]);
assert.ok(explainLines(runs, false)[0].includes("the pawn runs"));
assert.ok(!explainLines(runs, false)[0].includes("other pieces"));
assert.ok(explainLines(runs, false, true)[0].includes("other pieces on the board can change it"));
assert.ok(explainLines(e.analyze("8/8/8/3k4/8/3K4/8/8 w - - 0 1").explain, false).join(" ").includes("opposition"));
assert.ok(explainLines(e.analyze("8/8/8/4P3/7k/8/8/K7 b - - 0 1").explain, true)[0].includes("extra step"));

// named positions
assert.deepEqual(e.analyze("1K1k4/1P6/8/8/8/8/r7/2R5 w - - 0 1").patterns, [{ name: "lucena", attacker_black: false }]);
assert.deepEqual(e.analyze("2r5/R7/8/8/8/8/1p6/1k1K4 b - - 0 1").patterns, [{ name: "lucena", attacker_black: true }]);
assert.deepEqual(e.analyze("4k3/7R/1r6/5K2/4P3/8/8/8 b - - 0 1").patterns.map((p) => p.name), ["philidor"]);
assert.deepEqual(e.analyze("R7/6k1/P4r2/8/2K5/8/8/8 w - - 0 1").patterns.map((p) => p.name), ["vancura"]);
assert.deepEqual(e.analyze("8/5k2/8/8/3K4/8/4P3/8 w - - 0 1").patterns.map((p) => p.name), ["key-squares"]);
assert.deepEqual(e.analyze("8/5k2/8/8/3K4/8/4PP2/8 w - - 0 1").patterns, []);
for (const n of ["lucena", "philidor", "vancura", "key-squares", "runaway-pawn", "rook-pawn-corner", "wrong-bishop"]) {
  assert.ok(PATTERN_INFO[n].title && PATTERN_INFO[n].textbook && PATTERN_INFO[n].idea.length > 40, n);
}
assert.deepEqual(e.analyze("8/8/4K3/8/4P3/8/8/k7 w - - 0 1").patterns, [{ name: "key-squares", attacker_black: false }]);
assert.deepEqual(e.analyze("k7/4B3/PK6/8/8/8/8/8 w - - 0 1").patterns, [{ name: "wrong-bishop", attacker_black: false }]);
assert.deepEqual(e.analyze("k7/8/8/P7/8/8/8/K7 w - - 0 1").patterns, [{ name: "rook-pawn-corner", attacker_black: false }]);
assert.deepEqual(e.analyze("8/8/8/8/4P3/8/8/k6K w - - 0 1").patterns, [{ name: "runaway-pawn", attacker_black: false }]);
assert.equal(patternStat([{ name: "lucena", games: 0 }], "lucena"), null);
assert.equal(movesHtml(undefined), ""); // older data has no notation
assert.equal(
  movesHtml("2... Kg7 3. Rd7?? {Blunder. <b>Rd8</b> was best.} Kf6? Ke5?! 1-0"),
  '2... Kg7 3. <span class="blunder">Rd7??</span> <span class="cm">{Blunder. &lt;b&gt;Rd8&lt;/b&gt; was best.}</span> ' +
    '<span class="blunder">Kf6?</span> Ke5?! 1-0',
);
assert.equal(patternStat(undefined, "lucena"), null); // older data has no patterns
assert.equal(patternStat([{ name: "lucena", games: 5 }], "lucena").games, 5);

console.log("wasm smoke ok", a.version, a.signature);

// ---- playing a position out (rules from the WASM module) ----
{
  const pick = (g, san) => current(g).moves.find((m) => m.san === san);
  const step = (g, san) => {
    const m = pick(g, san);
    assert.ok(m, `${san} is not legal in ${current(g).fen}: ${current(g).moves.map((x) => x.san)}`);
    return play(e, g, m);
  };
  // Rejected positions say why.
  assert.match(newGame(e, "4k3/8/8/8/8/8/4R3/4K3 w - - 0 1").error, /just moved/);
  // Legal moves only: a king cannot step next to the other king.
  let g = newGame(e, "8/8/8/8/8/5k2/8/4K2R w - - 0 1");
  assert.ok(!pick(g, "Kf2") && pick(g, "Rh3+") && sideToMove(g) === "w");
  assert.equal(movesFrom(g, 4).length, 3); // Kd1, Kd2 and Kf1; e2 and f2 touch the black king
  // A scripted mate: ladder with two rooks.
  g = newGame(e, "6k1/8/8/8/8/8/R7/1R4K1 w - - 0 1");
  for (const san of ["Ra7", "Kh8", "Rb8#"]) g = step(g, san);
  assert.equal(outcome(g).over, true);
  assert.equal(outcome(g).result, "white");
  assert.match(outcome(g).text, /Checkmate\. White wins/);
  assert.deepEqual(notation(g).map((r) => [r.no, r.white, r.black]), [[1, "Ra7", "Kh8"], [2, "Rb8#", null]]);
  // Undo takes a move back, and does nothing at the start.
  assert.equal(undo(g).moves.length, 2);
  assert.equal(undo(newGame(e, "6k1/8/8/8/8/8/R7/1R4K1 w - - 0 1")).moves.length, 0);
  // Stalemate and insufficient material end the game as draws.
  assert.equal(outcome(newGame(e, "7k/5Q2/6K1/8/8/8/8/8 b - - 0 1")).result, "draw");
  assert.match(outcome(newGame(e, "8/8/8/4k3/8/8/8/KB6 w - - 0 1")).text, /enough material/);
  // Promotion: four choices on the same squares, notated with the piece.
  g = newGame(e, "8/4P1k1/8/8/8/8/8/K7 w - - 0 1");
  const promos = movesFrom(g, 52).filter((m) => m.to === 60).map((m) => m.san).sort();
  assert.deepEqual(promos, ["e8=B", "e8=N+", "e8=Q", "e8=R"]);
  // Threefold repetition: shuffle the kings back and forth.
  g = newGame(e, "8/8/8/4k3/8/8/8/R3K3 w - - 0 1"); // only the kings move
  for (let i = 0; i < 2; i++) for (const san of ["Kd1", "Kd5", "Ke1", "Ke5"]) g = step(g, san);
  assert.equal(occurrences(g), 3);
  assert.match(outcome(g).text, /three times/);
  // The 50-move clock comes from the FEN.
  assert.match(outcome(newGame(e, "8/8/8/4k3/8/8/4P3/K7 w - - 100 70")).text, /50 moves/);
  // Notation starting with Black to move numbers the first move with a black entry only.
  g = newGame(e, "4k3/8/8/8/8/8/4P3/4K3 b - - 0 7");
  g = step(step(g, "Kd8"), "e3");
  assert.deepEqual(notation(g).map((r) => [r.no, r.white, r.black]), [[7, null, "Kd8"], [8, "e3", null]]);
  // Talking to an engine: UCI names for squares and moves, the position command, and the way back.
  assert.equal(squareUci(0), "a1");
  assert.equal(squareUci(63), "h8");
  g = newGame(e, "8/4P1k1/8/8/8/8/8/K7 w - - 0 1");
  assert.equal(uciOf(pick(g, "e8=N+")), "e7e8n");
  assert.equal(uciOf(pick(g, "Kb2")), "a1b2");
  assert.equal(moveFromUci(g, "e7e8q").san, "e8=Q");
  assert.equal(moveFromUci(g, "e7e8k"), null);
  assert.equal(moveFromUci(g, "a1h8"), null);
  assert.equal(positionCommand(g), "position fen 8/4P1k1/8/8/8/8/8/K7 w - - 0 1");
  g = step(step(g, "Kb2"), "Kg6");
  assert.equal(positionCommand(g), "position fen 8/4P1k1/8/8/8/8/8/K7 w - - 0 1 moves a1b2 g7g6");
  assert.equal(moveFromUci(g, "e7e8q").san, "e8=Q+"); // the king on g6 is now on its diagonal
  assert.equal(usableMove("(none)"), null);
  assert.equal(usableMove("e2e4"), "e2e4");
  assert.ok(LEVELS.length >= 4 && LEVELS.every((l) => l.id && l.label && l.movetime > 0));
  console.log("play ok");
}

// Historic library: titles carry the year, and only known sources become links.
{
  assert.equal(gameYear("1927.09.17"), "1927");
  assert.equal(gameYear("1927.??.??"), "1927");
  assert.equal(gameYear("????.??.??"), "");
  assert.equal(gameYear(undefined), "");
  assert.equal(gameTitle({ white: "A", black: "B", event: "World Championship 28th", date: "1972.??.??" }), "A \u2013 B (World Championship 28th, 1972)");
  assert.equal(gameTitle({ white: "A", black: "B", event: "Open", date: "" }), "A \u2013 B (Open)");
  assert.equal(gameTitle({ white: "A", black: "B", date: "1890.??.??" }), "A \u2013 B (1890)");
  assert.equal(gameTitle({ white: "A", black: "B", event: "WCh 2023", date: "2023.04.09" }), "A \u2013 B (WCh 2023)");
  assert.equal(gameTitle({}), "Game");
  assert.equal(sourceLink("https://lichess.org/broadcast/x/y/z").label, "Open the game on Lichess");
  assert.match(sourceLink("https://pgnmentor.com/events/WorldChamp1972.pgn").label, /PGN Mentor/);
  assert.equal(sourceLink("javascript:alert(1)"), null);
  assert.equal(sourceLink("https://evil.example/https://lichess.org/"), null);
  assert.equal(sourceLink(undefined), null);
  console.log("library ok");
}

// Tabs: keyboard movement follows the ARIA pattern and skips a hidden tab.
{
  assert.deepEqual(TABS, ["game", "catalog", "history", "rules"]);
  const all = TABS;
  assert.equal(nextTab(all, "game", "ArrowRight"), "catalog");
  assert.equal(nextTab(all, "rules", "ArrowRight"), "game"); // wraps
  assert.equal(nextTab(all, "game", "ArrowLeft"), "rules"); // wraps
  assert.equal(nextTab(all, "catalog", "Home"), "game");
  assert.equal(nextTab(all, "game", "End"), "rules");
  const noLibrary = ["game", "catalog"];
  assert.equal(nextTab(noLibrary, "catalog", "ArrowRight"), "game");
  assert.equal(nextTab(noLibrary, "game", "End"), "catalog");
  assert.equal(nextTab(all, "game", "a"), null);
  assert.equal(nextTab(noLibrary, "history", "ArrowRight"), null); // not shown
  assert.equal(tabFromHash("#catalog"), "catalog");
  assert.equal(tabFromHash("#history"), "history");
  assert.equal(tabFromHash(""), "game");
  assert.equal(tabFromHash("#nonsense"), "game");
  console.log("tabs ok");
}

// Historic games for the Game tab: same piece set only, closest class first, then oldest.
{
  const g = (signature, coarse, date, fen) => ({ signature, coarse, date, fen });
  const lib = [
    g("KRPvKR", [0, 0, 0, 0, 0, 0, 0, 0, 0], "1960.??.??", "a"),
    g("KRPvKR", [1, 1, 1, 1, 1, 1, 1, 1, 1], "1890.??.??", "b"),
    g("KPvK", [1, 1, 1, 1, 1, 1, 1, 1, 1], "1900.??.??", "c"),
    g("KRPvKR", [1, 1, 1, 1, 1, 1, 1, 1, 0], "1927.??.??", "d"),
  ];
  const want = [1, 1, 1, 1, 1, 1, 1, 1, 1];
  assert.deepEqual(historyMatches(lib, "KRPvKR", want).map((x) => x.fen), ["b", "d", "a"]);
  assert.deepEqual(historyMatches(lib, "KPvK", want).map((x) => x.fen), ["c"]);
  assert.deepEqual(historyMatches(lib, "KQvK", want), []);
  assert.equal(historyMatches(lib, "KRPvKR", want, 2).length, 2);
  assert.deepEqual(historyMatches([], "KPvK", want), []);
  console.log("history matches ok");
}
