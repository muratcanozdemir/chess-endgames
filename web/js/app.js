import { loadEngine } from "./engine.js";
import { matchClasses, summarise, byTablebase, checkVersion } from "./lookup.js";
import {
  GLYPH, PRESETS, emptyBoard, boardFromFen, fenFromBoard, canPlace, place, move, problem, squareName, describe,
} from "./board.js";

const $ = (id) => document.getElementById(id);
const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));

const state = {
  board: boardFromFen(PRESETS[0].fen).board,
  stm: "w",
  tool: "hand", // "hand" | "erase" | a FEN piece letter
  picked: null, // square index picked up with the hand tool
  flipped: false,
};
let engine, manifest, timer;

// ---------- rendering ----------

function renderBoard() {
  const el = $("board");
  el.innerHTML = "";
  for (let r = 0; r < 8; r++) {
    for (let f = 0; f < 8; f++) {
      const rank = state.flipped ? r : 7 - r;
      const file = state.flipped ? 7 - f : f;
      const idx = rank * 8 + file;
      const piece = state.board[idx];
      const b = document.createElement("button");
      b.type = "button";
      b.className = `sq ${(rank + file) % 2 ? "light" : "dark"}${state.picked === idx ? " picked" : ""}`;
      b.dataset.idx = idx;
      b.setAttribute("aria-label", `${squareName(idx)}${piece ? " " + piece : ""}`);
      b.textContent = piece ? GLYPH[piece] : "";
      if (piece) b.classList.add(piece === piece.toUpperCase() ? "w" : "b");
      b.draggable = !!piece;
      if (f === 0) b.dataset.rank = rank + 1;
      if (r === 7) b.dataset.file = "abcdefgh"[file];
      el.appendChild(b);
    }
  }
}

function renderPalette() {
  const el = $("palette");
  el.innerHTML = "";
  const add = (tool, label, text) => {
    const b = document.createElement("button");
    b.type = "button";
    b.className = `tool${state.tool === tool ? " active" : ""}${tool.length === 1 && tool === tool.toUpperCase() ? " w" : ""}`;
    b.dataset.tool = tool;
    b.title = label;
    b.textContent = text;
    b.draggable = tool.length === 1 && tool !== "hand";
    el.appendChild(b);
  };
  add("hand", "Move pieces", "✋");
  for (const p of "KQRBNPkqrbnp") add(p, `Place ${p}`, GLYPH[p]);
  add("erase", "Erase", "🗑");
}

function setStatus(html, cls = "") {
  const el = $("result");
  el.className = cls;
  el.innerHTML = html;
}

// ---------- classification ----------

function bar(l, d, w) {
  const n = l + d + w || 1;
  const pc = (x) => Math.round((100 * x) / n);
  return (
    `<div class="bar" role="img" aria-label="lost ${pc(l)}%, drew ${pc(d)}%, won ${pc(w)}%">` +
    `<span class="l" style="width:${(100 * l) / n}%">${l ? pc(l) + "%" : ""}</span>` +
    `<span class="d" style="width:${(100 * d) / n}%">${d ? pc(d) + "%" : ""}</span>` +
    `<span class="w" style="width:${(100 * w) / n}%">${w ? pc(w) + "%" : ""}</span></div>`
  );
}

async function classify() {
  const fen = fenFromBoard(state.board, state.stm);
  $("fen").value = fen;
  const side = state.stm === "w" ? "White" : "Black";
  const bad = problem(state.board);
  if (bad) return setStatus(`<p class="hint">${esc(bad)}</p>`);
  const a = engine.analyze(fen);
  if (!a.ok) return setStatus(`<p class="err">${esc(a.error)}</p>`);
  let html = `<h2>${esc(describe(a.signature))}</h2><p class="sub">${esc(a.signature)} · ${side} to move</p>`;
  if (!manifest) {
    return setStatus(html + "<p>The position is understood. No game data is published yet.</p>");
  }
  const pieces = state.board.filter(Boolean).length;
  if (manifest.max_pieces && pieces > manifest.max_pieces) {
    return setStatus(html + `<p class="hint">This dataset covers endgames with up to ${manifest.max_pieces} pieces; this position has ${pieces}.</p>`);
  }
  try {
    checkVersion(a.version, manifest.feature_version);
    const entry = manifest.shards.find((s) => s.signature === a.signature);
    if (!entry) return setStatus(html + "<p>No games with this piece set in the dataset.</p>");
    const shard = await (await fetch(`data/${entry.file}`)).json();
    checkVersion(a.version, shard.feature_version);
    const exact = summarise(matchClasses(shard, a.features));
    // Canonical white is the side with more material; features[0] says who is on move there.
    const [w, b] = a.signature.split("v");
    const who = w === b ? "the side to move" : a.features[0] === 0 ? "the side with more material (on move)" : "the side with less material (on move)";
    const rows = exact.length ? exact : byTablebase(shard.classes, a.features[0]);
    if (exact.length) {
      html += `<p>Strong players who reached <b>similar positions</b> (same piece set, same side to move, same structure). Scored for ${who}:</p>`;
    } else if (rows.length) {
      html += `<p class="hint">No game reached a position quite like this one, so here are <b>all ${esc(describe(a.signature).toLowerCase())}</b> games in the dataset <b>with the same side to move</b>, split by what the tablebase says. Scored for ${who}.</p>`;
    } else {
      return setStatus(html + `<p class="hint">No ${esc(describe(a.signature).toLowerCase())} game in the dataset had ${who} on move. Try switching the side to move.</p>`);
    }
    for (const r of rows) {
      html +=
        `<div class="row"><div><b>Tablebase says: ${r.tablebase}</b> <small>${r.games} game${r.games === 1 ? "" : "s"}</small></div>` +
        bar(r.losses, r.draws, r.wins) + "</div>";
    }
    html += `<p class="legend"><span class="l">lost</span><span class="d">drew</span><span class="w">won</span></p>`;
    setStatus(html);
  } catch (e) {
    setStatus(`<p class="err">${esc(e.message)}</p>`);
  }
}

function changed() {
  state.picked = null;
  renderBoard();
  clearTimeout(timer);
  timer = setTimeout(classify, 150);
}

// ---------- interaction ----------

function onSquare(idx) {
  const t = state.tool;
  if (t === "erase") state.board = place(state.board, idx, null);
  else if (t === "hand") {
    if (state.picked === null) {
      if (state.board[idx]) {
        state.picked = idx;
        return renderBoard();
      }
      return;
    }
    state.board = move(state.board, state.picked, idx);
  } else if (canPlace(t, idx)) state.board = place(state.board, idx, t);
  else return setStatus('<p class="hint">Pawns cannot stand on the first or last rank.</p>');
  changed();
}

$("board").addEventListener("click", (e) => {
  const sq = e.target.closest(".sq");
  if (sq) onSquare(Number(sq.dataset.idx));
});
$("board").addEventListener("dragstart", (e) => {
  const sq = e.target.closest(".sq");
  if (sq) e.dataTransfer.setData("text/plain", `sq:${sq.dataset.idx}`);
});
$("board").addEventListener("dragover", (e) => e.preventDefault());
$("board").addEventListener("drop", (e) => {
  e.preventDefault();
  const sq = e.target.closest(".sq");
  if (!sq) return;
  const to = Number(sq.dataset.idx);
  const [kind, v] = e.dataTransfer.getData("text/plain").split(":");
  if (kind === "sq") state.board = move(state.board, Number(v), to);
  else if (kind === "piece" && canPlace(v, to)) state.board = place(state.board, to, v);
  changed();
});
$("palette").addEventListener("click", (e) => {
  const b = e.target.closest(".tool");
  if (!b) return;
  state.tool = b.dataset.tool;
  state.picked = null;
  renderPalette();
  renderBoard();
});
$("palette").addEventListener("dragstart", (e) => {
  const b = e.target.closest(".tool");
  if (b && b.draggable) e.dataTransfer.setData("text/plain", `piece:${b.dataset.tool}`);
});

$("stm").addEventListener("change", (e) => {
  state.stm = e.target.value;
  changed();
});
$("flip").addEventListener("click", () => {
  state.flipped = !state.flipped;
  renderBoard();
});
$("clear").addEventListener("click", () => {
  state.board = emptyBoard();
  changed();
});
$("preset").addEventListener("change", (e) => {
  if (e.target.value === "") return;
  loadFen(PRESETS[Number(e.target.value)].fen);
  e.target.value = "";
});
$("fen").addEventListener("change", (e) => loadFen(e.target.value));

function loadFen(fen) {
  try {
    const p = boardFromFen(fen);
    state.board = p.board;
    state.stm = p.stm;
    $("stm").value = p.stm;
    changed();
  } catch (err) {
    setStatus(`<p class="err">Could not read that FEN: ${esc(err.message)}</p>`);
  }
}

// ---------- start ----------

async function init() {
  $("preset").innerHTML =
    '<option value="">Example positions…</option>' +
    PRESETS.map((p, i) => `<option value="${i}">${esc(p.name)}</option>`).join("");
  renderPalette();
  renderBoard();
  engine = await loadEngine("endgames_wasm.wasm");
  try {
    const r = await fetch("data/manifest.json");
    if (!r.ok) throw new Error(r.status);
    manifest = await r.json();
    const games = manifest.shards.reduce((n, s) => n + s.games, 0);
    $("dataset").textContent = `${manifest.shards.length} piece sets, ${games} games`;
  } catch {
    $("dataset").textContent = "no dataset published yet";
  }
  classify();
}

init().catch((e) => setStatus(`<p class="err">${esc(e.message)}</p>`));
