import { loadEngine } from "./engine.js";
import { levelledLookup, checkVersion, MIN_GAMES } from "./lookup.js";
import {
  PRESETS, emptyBoard, boardFromFen, fenFromBoard, canPlace, place, move, problem, squareName, describe, pieceSrc,
} from "./board.js";
import { miniBoardHtml } from "./mini.js";
import {
  VERDICT, WORD, pct, describeClass, compareGame, exampleGames, entryMove, gameTitle,
  headline, headlineText, overlayModel, explainLines, PATTERN_INFO, patternStat,
} from "./insight.js";

const DATA_FORMAT = 2;
const $ = (id) => document.getElementById(id);
const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));

const state = {
  board: boardFromFen(PRESETS[0].fen).board,
  stm: "w",
  tool: "hand", // "hand" | "erase" | a FEN piece letter
  picked: null, // square index picked up with the hand tool
  flipped: false,
  game: null, // {ex, tb}: a real game loaded onto the board, while the position is unchanged
  gameList: [], // games listed under the result, indexed by data-game
  browse: null, // {sig, classes}: classes listed in the browse panel, indexed by data-cls
  showAllSets: false,
  explain: null, // overlay facts for the position on the board (from the WASM module)
  showExplain: true,
};
let classifySeq = 0;
let engine, manifest, timer;
const shards = new Map();

// ---------- board and palette ----------

function pieceImg(p) {
  return `<img class="pc" src="${pieceSrc(p)}" alt="${p}" draggable="false">`;
}

function renderBoard() {
  const el = $("board");
  el.innerHTML = "";
  const overlay = state.explain && state.showExplain ? overlayModel(state.explain, state.flipped) : null;
  for (let r = 0; r < 8; r++) {
    for (let f = 0; f < 8; f++) {
      const rank = state.flipped ? r : 7 - r;
      const file = state.flipped ? 7 - f : f;
      const idx = rank * 8 + file;
      const piece = state.board[idx];
      const b = document.createElement("button");
      b.type = "button";
      const marks = overlay?.marks.get(idx) ?? [];
      b.className = `sq ${(rank + file) % 2 ? "light" : "dark"}${state.picked === idx ? " picked" : ""}${marks.map((m) => " " + m).join("")}`;
      b.dataset.idx = idx;
      b.setAttribute("aria-label", `${squareName(idx)}${piece ? " " + piece : ""}`);
      b.innerHTML = piece ? pieceImg(piece) : "";
      b.draggable = !!piece;
      if (f === 0) b.dataset.rank = rank + 1;
      if (r === 7) b.dataset.file = "abcdefgh"[file];
      el.appendChild(b);
    }
  }
  if (overlay) el.insertAdjacentHTML("beforeend", kingLine(overlay.line));
}

/** A dashed line between the two kings with the distance on it. */
function kingLine(l) {
  const mx = (l.x1 + l.x2) / 2;
  const my = (l.y1 + l.y2) / 2;
  return (
    `<svg class="ov" viewBox="0 0 8 8" preserveAspectRatio="none" aria-hidden="true">` +
    `<line x1="${l.x1}" y1="${l.y1}" x2="${l.x2}" y2="${l.y2}" class="kk"/>` +
    `<circle cx="${mx}" cy="${my}" r="0.2" class="kkdot"/>` +
    `<text x="${mx}" y="${my + 0.09}" text-anchor="middle" class="kktext">${l.label}</text></svg>`
  );
}

function renderPalette() {
  const el = $("palette");
  el.innerHTML = "";
  const add = (tool, label, html) => {
    const b = document.createElement("button");
    b.type = "button";
    b.className = `tool${state.tool === tool ? " active" : ""}`;
    b.dataset.tool = tool;
    b.title = label;
    b.innerHTML = html;
    b.draggable = tool.length === 1 && tool !== "hand";
    el.appendChild(b);
  };
  add("hand", "Move pieces", "✋");
  for (const p of "KQRBNPkqrbnp") add(p, `Place ${p}`, pieceImg(p));
  add("erase", "Erase", "🗑");
}

function setStatus(html) {
  $("result").innerHTML = html;
}

// ---------- classification ----------

/** Stacked bar of lost/drew/won; `marker` (0, 1 or 2) points at where one real game falls. */
function bar(l, d, w, marker = null) {
  const n = l + d + w || 1;
  const p = (x) => Math.round((100 * x) / n);
  let mk = "";
  if (marker !== null) {
    const centre = [l / 2, l + d / 2, l + d + w / 2][marker];
    mk = `<span class="mk spoil" style="left:${(100 * centre) / n}%" title="this game">▲</span>`;
  }
  return (
    `<div class="barwrap"><div class="bar" role="img" aria-label="lost ${p(l)}%, drew ${p(d)}%, won ${p(w)}%">` +
    `<span class="l" style="width:${(100 * l) / n}%">${l ? p(l) + "%" : ""}</span>` +
    `<span class="d" style="width:${(100 * d) / n}%">${d ? p(d) + "%" : ""}</span>` +
    `<span class="w" style="width:${(100 * w) / n}%">${w ? p(w) + "%" : ""}</span></div>${mk}</div>`
  );
}

const EXPLAIN_KEY =
  `<p class="key"><span class="sw zone"></span> shaded square (red when the defending king is inside it) \u00B7 ` +
  `<span class="dot"></span> the pawn's path \u00B7 <span class="sw promo"></span> promotion square \u00B7 dashed line: distance between the kings</p>`;
/** A box that names the textbook position the board shows, with how real games went from it. */
function patternBox(found) {
  let html = "";
  for (const f of found ?? []) {
    const info = PATTERN_INFO[f.name];
    if (!info) continue;
    const stat = patternStat(manifest?.patterns, f.name);
    const pawnSide = f.attacker_black ? "Black" : "White";
    html +=
      `<div class="pat"><b>${esc(info.title)}</b> <span class="textbook">${esc(info.textbook)}</span>` +
      `<details><summary>About this position</summary><p>${esc(info.idea)}</p>` +
      (stat
        ? `<p class="hint">${stat.games} real games reached this position (counted the first time each game did). The tablebase agrees with the textbook in ${pct(stat.tb_agreement)} of them. ` +
          `How ${pawnSide}, the side with the pawn, did:</p>${bar(stat.human[0], stat.human[1], stat.human[2])}`
        : "") +
      `</details></div>`;
  }
  return html;
}

function renderNamed() {
  let h = "";
  for (const [name, info] of Object.entries(PATTERN_INFO)) {
    const stat = patternStat(manifest.patterns, name);
    if (!stat) continue;
    const shown = stat.examples.slice(0, 4);
    h +=
      `<div class="crow">${miniBoardHtml(stat.examples[0].fen)}<div class="cbody">` +
      `<div><b>${esc(info.title)}</b> <span class="textbook">${esc(info.textbook)}</span></div>` +
      `<div><small>${stat.games} games \u00B7 the tablebase agrees with the textbook in ${pct(stat.tb_agreement)}</small></div>` +
      `${bar(stat.human[0], stat.human[1], stat.human[2])}` +
      `<small class="hint">How the side with the pawn did.</small>` +
      `<details><summary>About this position</summary><p class="hint">${esc(info.idea)}</p></details>` +
      `<details><summary>Example games (${shown.length})</summary><div class="exs">${shown.map((ex, i) => `<button type="button" data-pat="${name}" data-ex="${i}">\u25B6 ${esc(gameTitle(ex))} \u2013 ${WORD[ex.human]}</button>`).join("")}</div></details>` +
      `</div></div>`;
  }
  $("named").innerHTML = h
    ? `<details class="fold"><summary>Named positions <small>(textbook endings found in the games, checked against the tablebase)</small></summary>${h}</details>`
    : "";
}

const placement = (fen) => fen.split(" ").slice(0, 2).join(" ");
const safeUrl = (u) => (typeof u === "string" && u.startsWith("https://lichess.org/") ? u : null);

async function loadShard(entry) {
  if (!shards.has(entry.file)) {
    const shard = await (await fetch(`data/${entry.file}`)).json();
    checkVersion(manifest.feature_version, shard.feature_version);
    shards.set(entry.file, shard);
  }
  return shards.get(entry.file);
}

function gameCallout(game, found, side) {
  const row = found.rows.find((r) => r.tablebase === VERDICT[game.tb]);
  const c = compareGame(game.ex, game.tb, row);
  const verdictText = {
    "dropped points": "so the player to move <b>dropped points</b>",
    "gained points": "so the player to move <b>gained points</b> (the opponent erred)",
    "as the tablebase predicts": "<b>as the tablebase predicts</b>",
  }[c.kind];
  const sameText = c.same
    ? ` Among the ${c.same.of} games in this comparison with the same tablebase verdict, <b>${pct(c.same.share)}</b> (${c.same.n}) ended the same way.`
    : "";
  const url = safeUrl(game.ex.url);
  return (
    `<div class="callout"><b>${esc(gameTitle(game.ex))}</b>` +
    `<span class="meta">${game.pattern ? "reached at move" : "endgame began at move"} ${entryMove(game.ex)}</span>` +
    `<details class="hintbox"><summary>Hint</summary>` +
    `<p>The tablebase says <b>${c.verdict}</b> for ${side}; ` +
    `${side} actually <b>${c.result}</b>, ${verdictText}.${sameText}` +
    (game.ex.flagged ? " A mistake was marked later in this endgame." : "") +
    `</p></details>` +
    (url ? `<a href="${esc(url)}" target="_blank" rel="noopener">Open the game on Lichess \u2197</a>` : "") +
    `</div>`
  );
}

function gamesList(found) {
  state.gameList = exampleGames(found.classes, 6);
  if (!state.gameList.length) return "";
  let h = `<h3>Real games from these classes</h3><p class="hint">Click one to put its position on the board and see how it compares.</p><div class="gcards">`;
  state.gameList.forEach((g, i) => {
    const url = safeUrl(g.ex.url);
    h +=
      `<div class="gcard">${miniBoardHtml(g.ex.fen)}<div class="gbody"><b>${esc(gameTitle(g.ex))}</b>` +
      `<small>move ${entryMove(g.ex)} \u00B7 tablebase ${VERDICT[g.tb]} \u00B7 player to move ${WORD[g.ex.human]}` +
      `${g.ex.flagged ? " \u00B7 mistake marked" : ""}</small>` +
      `<div class="btns"><button type="button" data-game="${i}">Show on board</button>` +
      (url ? ` <a href="${esc(url)}" target="_blank" rel="noopener">Lichess \u2197</a>` : "") +
      `</div></div></div>`;
  });
  return h + "</div>";
}

async function classify() {
  const seq = ++classifySeq;
  const fen = fenFromBoard(state.board, state.stm);
  $("fen").value = fen;
  if (state.game && placement(state.game.ex.fen) !== placement(fen)) state.game = null;
  const side = state.stm === "w" ? "White" : "Black";
  const bad = problem(state.board);
  if (bad) return setStatus(`<p class="hint">${esc(bad)}</p>`);
  const a = engine.analyze(fen);
  if (!a.ok) return setStatus(`<p class="err">${esc(a.error)}</p>`);
  state.explain = a.explain;
  renderBoard();
  let html = `<h2>${esc(describe(a.signature))}</h2><p class="sub">${esc(a.signature)} · ${side} to move</p>`;
  const head = html; // title and side to move
  let why = "";
  if (state.showExplain) {
    why = `<ul class="why">${explainLines(a.explain, state.stm === "b", state.board.some((p) => p && !"KPkp".includes(p))).map((t) => `<li>${esc(t)}</li>`).join("")}</ul>`;
    if (a.explain.pawns.length) why += EXPLAIN_KEY;
    why = `<details class="fold"><summary>What the board shows</summary>${why}</details>`;
  }
  const named = patternBox(a.patterns);
  html = head + named + why; // what the early returns below show
  if (!manifest) return setStatus(html + "<p>The position is understood. No game data is published yet.</p>");
  const pieces = state.board.filter(Boolean).length;
  if (manifest.max_pieces && pieces > manifest.max_pieces) {
    return setStatus(html + `<p class="hint">This dataset covers endgames with up to ${manifest.max_pieces} pieces; this position has ${pieces}.</p>`);
  }
  try {
    checkVersion(a.version, manifest.feature_version);
    const entry = manifest.shards.find((s) => s.signature === a.signature);
    if (!entry) return setStatus(html + "<p>No games with this piece set in the dataset.</p>");
    const shard = await loadShard(entry);
    if (seq !== classifySeq) return; // the position changed while the data was loading
    // Canonical white is the side with more material; coarse[0] says who is on move there.
    const [w, b] = a.signature.split("v");
    const who = w === b ? "the side to move" : a.coarse[0] === 0 ? "the side with more material (on move)" : "the side with less material (on move)";
    const found = levelledLookup(shard, a.coarse);
    if (!found) return setStatus(html + `<p class="hint">No game in the dataset for this piece set.</p>`);
    // Top to bottom: what the position is, the loaded game, the named position (if any), the
    // answer (headline and numbers), the explanations folded away, and finally real games to try.
    html = head;
    if (state.game) html += gameCallout(state.game, found, side);
    html += named;
    const h = headline(found.classes);
    if (h) {
      const t = headlineText(h);
      html += `<div class="headline ${t.tone}"><span class="big">${t.big}</span><span class="unit">${esc(t.unit)}</span><p>${esc(t.text)}</p></div>`;
    }
    const set = esc(describe(a.signature).toLowerCase());
    html +=
      `<p class="basis">${found.thin ? '<span class="thin">Few games</span> ' : ""}` +
      `Based on <b>${found.games} game${found.games === 1 ? "" : "s"}</b> of ${set} with ${esc(found.level.label)}. Scored for ${who}.` +
      (found.thin ? ` Fewer than ${MIN_GAMES} games match, even after widening: treat as anecdotal.` : "") +
      `</p>`;
    for (const r of found.rows) {
      const marker = state.game && r.tablebase === VERDICT[state.game.tb] ? state.game.ex.human : null;
      html +=
        `<div class="row"><div><b>Tablebase says: ${r.tablebase}</b> <small>${r.games} game${r.games === 1 ? "" : "s"}</small></div>` +
        bar(r.losses, r.draws, r.wins, marker) + "</div>";
    }
    html += `<p class="legend"><span class="l">lost</span><span class="d">drew</span><span class="w">won</span></p>`;
    html += why;
    html += gamesList(found);
    setStatus(html);
  } catch (e) {
    setStatus(`<p class="err">${esc(e.message)}</p>`);
  }
}

function changed() {
  state.picked = null;
  state.explain = null; // stale until the new position is analysed
  renderBoard();
  clearTimeout(timer);
  timer = setTimeout(classify, 150);
}

/** A manual edit: forget any loaded real game. */
function edit() {
  state.game = null;
  changed();
}

// ---------- browse ----------

function renderSets() {
  const all = [...manifest.shards].sort((a, b) => b.games - a.games);
  const shown = state.showAllSets ? all : all.slice(0, 12);
  let h = "";
  for (const s of shown) {
    h +=
      `<button type="button" class="card" data-set="${esc(s.signature)}">${miniBoardHtml(s.example_fen)}` +
      `<b>${esc(describe(s.signature))}</b><small>${s.games} games · ${s.classes} classes</small>` +
      `<small>players scored ${pct(s.human_score)}, tablebase promised ${pct(s.tb_score)}</small></button>`;
  }
  if (all.length > shown.length) {
    h += `<button type="button" class="card more" id="allsets">Show all ${all.length} piece sets</button>`;
  }
  $("sets").innerHTML = h;
}

async function openSet(sig) {
  const entry = manifest.shards.find((s) => s.signature === sig);
  if (!entry) return;
  try {
    const shard = await loadShard(entry);
    const classes = [...shard.classes].sort((a, b) => b.games - a.games || a.tb - b.tb).slice(0, 8);
    state.browse = { sig, classes };
    let h =
      `<h3>${esc(describe(sig))}: the biggest classes</h3>` +
      `<p class="hint">A class groups similar positions. Click a game to put its position on the board and compare it with its class.</p>`;
    classes.forEach((c, ci) => {
      const tags = describeClass(c.coarse, sig).map((t) => `<span class="chip">${esc(t)}</span>`).join("");
      h +=
        `<div class="crow">${miniBoardHtml(c.example_fen)}<div class="cbody"><div>${tags}</div>` +
        `<div><b>Tablebase says: ${VERDICT[c.tb]}</b> <small>${c.games} games${c.flagged ? ` · mistake marked in ${c.flagged}` : ""}</small></div>` +
        bar(c.human[0], c.human[1], c.human[2]) +
        `<div class="exs">${(c.examples ?? []).map((ex, ei) => `<button type="button" data-cls="${ci}" data-ex="${ei}">▶ ${esc(gameTitle(ex))} – ${WORD[ex.human]}</button>`).join("")}</div>` +
        `</div></div>`;
    });
    $("classes").innerHTML = h;
    $("classes").scrollIntoView({ behavior: "smooth", block: "start" });
  } catch (e) {
    $("classes").innerHTML = `<p class="err">${esc(e.message)}</p>`;
  }
}

function showGame(game) {
  state.game = game;
  loadFen(game.ex.fen, true);
  $("board").scrollIntoView({ behavior: "smooth", block: "center" });
}

$("sets").addEventListener("click", (e) => {
  if (e.target.closest("#allsets")) {
    state.showAllSets = true;
    return renderSets();
  }
  const card = e.target.closest(".card[data-set]");
  if (card) openSet(card.dataset.set);
});
$("named").addEventListener("click", (e) => {
  const b = e.target.closest("button[data-pat]");
  if (!b) return;
  const stat = patternStat(manifest.patterns, b.dataset.pat);
  const ex = stat?.examples[Number(b.dataset.ex)];
  if (ex) showGame({ ex, tb: ex.tb, pattern: b.dataset.pat });
});
$("classes").addEventListener("click", (e) => {
  const b = e.target.closest("button[data-cls]");
  if (!b || !state.browse) return;
  const c = state.browse.classes[Number(b.dataset.cls)];
  showGame({ ex: c.examples[Number(b.dataset.ex)], tb: c.tb });
});
$("result").addEventListener("click", (e) => {
  const b = e.target.closest("button[data-game]");
  if (b) showGame(state.gameList[Number(b.dataset.game)]);
});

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
  edit();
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
  edit();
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
  edit();
});
$("explain").addEventListener("change", (e) => {
  state.showExplain = e.target.checked;
  renderBoard();
  classify();
});
$("flip").addEventListener("click", () => {
  state.flipped = !state.flipped;
  renderBoard();
});
$("clear").addEventListener("click", () => {
  state.board = emptyBoard();
  edit();
});
$("preset").addEventListener("change", (e) => {
  if (e.target.value === "") return;
  loadFen(PRESETS[Number(e.target.value)].fen);
  e.target.value = "";
});
$("fen").addEventListener("change", (e) => loadFen(e.target.value));

function loadFen(fen, keepGame = false) {
  try {
    const p = boardFromFen(fen);
    state.board = p.board;
    state.stm = p.stm;
    $("stm").value = p.stm;
    if (!keepGame) state.game = null;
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
    if (manifest.format !== DATA_FORMAT) {
      throw new Error(`data format ${manifest.format} is not understood by this page (expects ${DATA_FORMAT}); try a hard refresh`);
    }
    const games = manifest.shards.reduce((n, s) => n + s.games, 0);
    $("dataset").textContent = `${manifest.shards.length} piece sets, ${games} games · ${manifest.sources.join(", ")}`;
    renderSets();
    renderNamed();
  } catch (e) {
    manifest = undefined;
    $("dataset").textContent = "no dataset available";
    $("sets").innerHTML = `<p class="hint">${esc(e.message)}</p>`;
  }
  classify();
}

init().catch((e) => setStatus(`<p class="err">${esc(e.message)}</p>`));
