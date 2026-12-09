// Run: node tests/wasm_smoke.mjs  (after building the wasm; path via WASM env or default)
import { readFileSync } from "node:fs";
import assert from "node:assert/strict";
import { loadEngine } from "../web/js/engine.js";
import { boardFromFen, fenFromBoard, describe, place, move, canPlace, problem, PRESETS } from "../web/js/board.js";
import { matchClasses, summarise, byTablebase, checkVersion } from "../web/js/lookup.js";

const wasm = readFileSync(process.env.WASM ?? "target/wasm32-unknown-unknown/wasm/endgames_wasm.wasm");
const e = await loadEngine(wasm);

const a = e.analyze("8/5k2/8/8/3K4/8/4P3/8 w - - 0 1");
const b = e.analyze("8/2k5/8/8/4K3/8/3P4/8 w - - 0 1"); // a<->h mirror
assert.equal(a.ok, true);
assert.equal(a.signature, "KPvK");
assert.deepEqual(a, b);
assert.equal(e.analyze("garbage").ok, false);
assert.equal(e.analyze("r3k3/8/8/8/8/8/8/4K3 w q - 0 1").ok, false);

const shard = { classes: [{ features: a.features, tb: 2, games: 3, human: [1, 1, 1], example_fen: "x" }] };
assert.equal(summarise(matchClasses(shard, a.features))[0].tablebase, "win");
assert.throws(() => checkVersion(a.version, "0000000000000000"));
checkVersion(a.version, a.version);
const agg = byTablebase([
  { tb: 2, games: 3, human: [0, 1, 2], example_fen: "a" },
  { tb: 2, games: 2, human: [1, 0, 1], example_fen: "b" },
  { tb: 1, games: 1, human: [0, 1, 0], example_fen: "c" },
]);
assert.deepEqual(agg.map((r) => [r.tablebase, r.games, r.losses, r.draws, r.wins]), [["win", 5, 1, 1, 3], ["draw", 1, 0, 1, 0]]);
const two = [
  { features: [0, 1], tb: 2, games: 4, human: [0, 0, 4], example_fen: "a" },
  { features: [1, 1], tb: 0, games: 3, human: [3, 0, 0], example_fen: "b" },
];
assert.deepEqual(byTablebase(two, 0).map((r) => [r.tablebase, r.games]), [["win", 4]]);
assert.deepEqual(byTablebase(two, 1).map((r) => [r.tablebase, r.games]), [["loss", 3]]);
assert.equal(byTablebase(two).length, 2); // no stm filter: both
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
console.log("wasm smoke ok", a.version, a.signature);
