// Run: node tests/wasm_smoke.mjs  (after building the wasm; path via WASM env or default)
import { readFileSync } from "node:fs";
import assert from "node:assert/strict";
import { loadEngine } from "../web/js/engine.js";
import { boardFromFen, fenFromBoard, describe, place, move, canPlace, problem, pieceSrc, PRESETS } from "../web/js/board.js";
import { miniBoardHtml } from "../web/js/mini.js";
import { describeClass, compareGame, exampleGames, entryMove, gameTitle, pct } from "../web/js/insight.js";
import { levelledLookup, byTablebase, checkVersion, MIN_GAMES } from "../web/js/lookup.js";

const wasm = readFileSync(process.env.WASM ?? "target/wasm32-unknown-unknown/wasm/endgames_wasm.wasm");
const e = await loadEngine(wasm);

const a = e.analyze("8/5k2/8/8/3K4/8/4P3/8 w - - 0 1");
const b = e.analyze("8/2k5/8/8/4K3/8/3P4/8 w - - 0 1"); // a<->h mirror
assert.equal(a.ok, true);
assert.equal(a.signature, "KPvK");
assert.deepEqual(a, b);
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

console.log("wasm smoke ok", a.version, a.signature);
