// Run: node tests/wasm_smoke.mjs  (after building the wasm; path via WASM env or default)
import { readFileSync } from "node:fs";
import assert from "node:assert/strict";
import { loadEngine } from "../web/js/engine.js";
import { matchClasses, summarise, checkVersion } from "../web/js/lookup.js";

const wasm = readFileSync(process.env.WASM ?? "target/wasm32-unknown-unknown/release/endgames_wasm.wasm");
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
console.log("wasm smoke ok", a.version, a.signature);
