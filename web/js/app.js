import { loadEngine } from "./engine.js";
import { matchClasses, summarise, checkVersion } from "./lookup.js";

const $ = (id) => document.getElementById(id);
const out = $("result");
let engine, manifest;

function show(html) {
  out.innerHTML = html;
}
const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));

async function init() {
  engine = await loadEngine("endgames_wasm.wasm");
  try {
    const r = await fetch("data/manifest.json");
    if (!r.ok) throw new Error(r.status);
    manifest = await r.json();
    $("dataset").textContent = `${manifest.shards.length} piece sets, ${manifest.shards.reduce((n, s) => n + s.games, 0)} games`;
  } catch {
    $("dataset").textContent = "no dataset published yet";
  }
}

async function run() {
  const a = engine.analyze($("fen").value.trim());
  if (!a.ok) return show(`<p class="err">${esc(a.error)}</p>`);
  let html = `<p><b>${esc(a.signature)}</b> <small>features ${esc(a.features.join(","))}</small></p>`;
  if (!manifest) return show(html + "<p>No dataset published yet: canonical form only.</p>");
  try {
    checkVersion(a.version, manifest.feature_version);
  } catch (e) {
    return show(`<p class="err">${esc(e.message)}</p>`);
  }
  const entry = manifest.shards.find((s) => s.signature === a.signature);
  if (!entry) return show(html + "<p>No data for this piece set.</p>");
  const shard = await (await fetch(`data/${entry.file}`)).json();
  checkVersion(a.version, shard.feature_version);
  const rows = summarise(matchClasses(shard, a.features));
  if (!rows.length) return show(html + "<p>No games in this position class.</p>");
  html += "<table><tr><th>tablebase says</th><th>games</th><th>lost</th><th>drew</th><th>won</th></tr>";
  for (const r of rows) {
    html += `<tr><td>${r.tablebase}</td><td>${r.games}</td><td>${r.losses}</td><td>${r.draws}</td><td>${r.wins}</td></tr>`;
  }
  show(html + "</table><p><small>Results are for the side to move.</small></p>");
}

$("go").addEventListener("click", run);
$("fen").addEventListener("keydown", (e) => e.key === "Enter" && run());
init().catch((e) => show(`<p class="err">${esc(e.message)}</p>`));
