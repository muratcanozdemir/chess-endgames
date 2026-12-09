// Checks the example positions against a built dataset: node tests/presets_check.mjs <data dir>
// Every preset must analyse, and its class (looked up like the page does) must have at least
// MIN_GAMES games, with real games to show. Needs `cargo build -p endgames-wasm --profile wasm
// --target wasm32-unknown-unknown` and a dataset (see book: Building a dataset).
import { readFileSync } from "node:fs";
import { loadEngine } from "../web/js/engine.js";
import { PRESETS } from "../web/js/board.js";
import { levelledLookup, checkVersion, MIN_GAMES } from "../web/js/lookup.js";

const dir = process.argv[2];
if (!dir) {
  console.error("usage: node tests/presets_check.mjs <data dir>");
  process.exit(2);
}
const wasm = process.argv[3] ?? "target/wasm32-unknown-unknown/wasm/endgames_wasm.wasm";
const engine = await loadEngine(readFileSync(wasm));
const manifest = JSON.parse(readFileSync(`${dir}/manifest.json`));
checkVersion(engine.analyze(PRESETS[0].fen).version, manifest.feature_version);
let bad = 0;
for (const p of PRESETS) {
  const a = engine.analyze(p.fen);
  const entry = a.ok && manifest.shards.find((s) => s.signature === a.signature);
  const found = entry && levelledLookup(JSON.parse(readFileSync(`${dir}/${entry.file}`)), a.coarse);
  const why = !a.ok ? a.error : !found ? "no games for this piece set" : found.thin ? `only ${found.games} games (< ${MIN_GAMES})` : !found.classes.some((c) => c.examples?.length) ? "no example games" : "";
  console.log(`${why ? "FAIL" : "ok  "} ${p.name} (${a.signature}) ${found ? `${found.level.id}/${found.games}` : ""} ${why}`);
  if (why) bad++;
}
if (bad) {
  console.error(`${bad} preset(s) have too few games: pick another position for them`);
  process.exit(1);
}
console.log(`all ${PRESETS.length} presets have at least ${MIN_GAMES} games`);
