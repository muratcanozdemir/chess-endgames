import { loadEngine } from "./engine.js";
import { levelledLookup, checkVersion, MIN_GAMES } from "./lookup.js";
import {
  PRESETS, emptyBoard, boardFromFen, fenFromBoard, canPlace, place, move, problem, squareName, describe, pieceSrc,
} from "./board.js";
import { miniBoardHtml } from "./mini.js";
import { newGame, current, movesFrom, play, undo, outcome, notation, sideToMove, positionCommand, moveFromUci } from "./play.js";
import { Opponent, LEVELS, usableMove } from "./opponent.js";
import { TABS, nextTab, tabFromHash } from "./tabs.js";
import {
  VERDICT, pct, describeClass, compareGame, exampleGames, entryMove, gameTitle,
  headline, headlineText, rangeText, overlayModel, explainLines, PATTERN_INFO, patternStat, movesHtml, sourceLink, gameYear, historyMatches,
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
  tab: "game", // "game" (board and result), "catalog" or "history"
  showAllSets: false,
  library: [], // every historic entry, oldest first (also the ones for smaller piece sets)
  libraryList: [], // the games the history tab lists, one per game, indexed by data-lib
  histList: [], // historic games listed under the result, indexed by data-hist
  showAllLibrary: false,
  explain: null, // overlay facts for the position on the board (from the WASM module)
  showExplain: true,
  mode: "setup", // "setup" (edit the position) or "play" (move pieces by the rules)
  play: null, // the game being played, see play.js
  sel: null, // square of the piece about to move
  last: null, // {from, to} of the last move played
  promo: null, // promotion choices waiting for a pick
  opp: "", // the side Stockfish plays: "w", "b", or "" for none
  level: "club", // id of the Stockfish level
};
let opponent = null; // the Stockfish worker, started when first needed
let thinking = false; // Stockfish is choosing a move
let engineSeq = 0; // changes whenever a search should be forgotten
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
  const playing = state.mode === "play" && state.play;
  const now = playing ? current(state.play) : null;
  const targets = new Map(); // square -> "capture" or "move" for the selected piece
  if (playing && state.sel !== null) {
    for (const m of movesFrom(state.play, state.sel)) targets.set(m.to, state.board[m.to] || m.san.includes("x") ? "capture" : "move");
  }
  const mine = (p) => p && (p === p.toUpperCase()) === (state.stm === "w");
  const kingSq = now?.check ? state.board.findIndex((p) => p === (state.stm === "w" ? "K" : "k")) : -1;
  for (let r = 0; r < 8; r++) {
    for (let f = 0; f < 8; f++) {
      const rank = state.flipped ? r : 7 - r;
      const file = state.flipped ? 7 - f : f;
      const idx = rank * 8 + file;
      const piece = state.board[idx];
      const b = document.createElement("button");
      b.type = "button";
      const marks = overlay?.marks.get(idx) ?? [];
      const isSel = playing ? state.sel === idx : state.picked === idx;
      const played = playing && state.last && (state.last.from === idx || state.last.to === idx);
      b.className =
        `sq ${(rank + file) % 2 ? "light" : "dark"}${isSel ? " picked" : ""}${played ? " last" : ""}` +
        `${idx === kingSq ? " incheck" : ""}${marks.map((m) => " " + m).join("")}`;
      b.dataset.idx = idx;
      b.setAttribute("aria-label", `${squareName(idx)}${piece ? " " + piece : ""}`);
      b.innerHTML = (piece ? pieceImg(piece) : "") + (targets.has(idx) ? `<i class="tgt ${targets.get(idx) === "capture" ? "cap" : ""}"></i>` : "");
      b.draggable = playing ? mine(piece) : !!piece;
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

/** The panel beside the board, and the two columns of games under it. */
function setStatus(html, games = "") {
  $("result").innerHTML = html;
  // A redraw of the same list (after "Show on board", say) keeps the place the reader scrolled to.
  const boxes = () => [...$("gamecols").querySelectorAll(".gamebox")];
  const before = boxes().map((b) => ({ html: b.innerHTML, top: b.scrollTop }));
  $("gamecols").innerHTML = games;
  for (const b of boxes()) {
    const old = before.find((x) => x.html === b.innerHTML);
    if (old) b.scrollTop = old.top;
  }
}

/** Folds the reader has opened; the panels are redrawn on every change and must keep them open. */
const openFolds = new Set();
const fold = (id, title, count, body) =>
  `<details class="fold" data-fold="${id}"${openFolds.has(id) ? " open" : ""}><summary>${title}${count === "" ? "" : ` <small>(${count})</small>`}</summary>${body}</details>`;
/** A window of fixed height that scrolls, so a long list takes no more room than a short one. */
const gameBox = (label, body) => `<div class="gamebox" tabindex="0" role="region" aria-label="${label}">${body}</div>`;
const gamesCount = (n) => `${n} game${n === 1 ? "" : "s"}`;
for (const id of ["result", "gamecols"]) {
  // `toggle` does not bubble, hence the capture phase
  $(id).addEventListener("toggle", (e) => {
    const name = e.target.dataset?.fold;
    if (name) openFolds[e.target.open ? "add" : "delete"](name);
  }, true);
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
    `<span class="w" style="width:${(100 * w) / n}%">${w ? p(w) + "%" : ""}</span></div>${mk}</div>` +
    `<small class="range">${rangeText(l, d, w)}</small>`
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
      `<details><summary>Example games (${shown.length})</summary><div class="exs">${shown.map((ex, i) => `<div class="ex"><span>${esc(gameTitle(ex))}</span>${gameButtons(`data-pat="${name}" data-ex="${i}"`)}</div>`).join("")}</div></details>` +
      `</div></div>`;
  }
  $("named").innerHTML = h
    ? `<details class="fold"><summary>Named positions <small>(textbook endings found in the games, checked against the tablebase)</small></summary>${h}</details>`
    : "";
}

const placement = (fen) => fen.split(" ").slice(0, 2).join(" ");
const sourceHtml = (u) => {
  const s = sourceLink(u);
  return s ? `<a href="${esc(s.href)}" target="_blank" rel="noopener">${esc(s.label)} \u2197</a>` : "";
};

// ---------- tabs ----------

const visibleTabs = () => TABS.filter((t) => !$("tab-" + t).hidden);

/** Show one tab. A tab that is hidden (no library) or unknown falls back to the game tab. */
function setTab(name, focus = false) {
  if (!TABS.includes(name) || $("tab-" + name).hidden) name = "game";
  state.tab = name;
  for (const t of TABS) {
    const on = t === name;
    $("tab-" + t).setAttribute("aria-selected", String(on));
    $("tab-" + t).tabIndex = on ? 0 : -1;
    $("panel-" + t).hidden = !on;
  }
  if (focus) $("tab-" + name).focus();
  const hash = name === "game" ? "" : `#${name}`;
  if (location.hash !== hash) window.history.replaceState(null, "", hash || location.pathname + location.search);
}

document.querySelector(".tabs").addEventListener("click", (e) => {
  const b = e.target.closest("[role=tab]");
  if (b) setTab(b.id.slice(4));
});
document.querySelector(".tabs").addEventListener("keydown", (e) => {
  const to = nextTab(visibleTabs(), state.tab, e.key);
  if (to) {
    e.preventDefault();
    setTab(to, true);
  }
});
window.addEventListener("hashchange", () => setTab(tabFromHash(location.hash)));

/** The hand-picked historic games (data/library.json), loaded when the page starts; `[]` if none. */
async function loadLibrary() {
  if (!manifest.library) return [];
  const lib = await (await fetch(`data/${manifest.library.file}`)).json();
  checkVersion(manifest.feature_version, lib.feature_version);
  return lib.games;
}

/** Show a real game's position, or start playing from it; `attrs` says which game of which list. */
const gameButtons = (attrs) =>
  `<button type="button" ${attrs}>Show on board</button><button type="button" ${attrs} data-play>\u25B6 Play</button>`;

function renderLibrary() {
  const games = (state.libraryList = state.library.filter((g) => !g.later));
  $("tab-history").hidden = !games.length;
  if (!games.length) {
    if (state.tab === "history") setTab("game");
    return;
  }
  const shown = state.showAllLibrary ? games : games.slice(0, 12);
  let h = "";
  shown.forEach((g, i) => {
    h +=
      `<div class="card game">${miniBoardHtml(g.fen)}` +
      `<b>${esc(g.white)} \u2013 ${esc(g.black)}</b>` +
      `<small>${esc(gameYear(g.date))} \u00b7 ${esc(describe(g.signature))}</small>` +
      `<small>${esc(g.note || g.event)}</small><div class="btns">${gameButtons(`data-lib="${i}"`)}</div></div>`;
  });
  if (games.length > shown.length) h += `<button type="button" class="card more" id="alllib">Show all ${games.length} games</button>`;
  $("library").innerHTML = h;
}

async function loadShard(entry) {
  if (!shards.has(entry.file)) {
    const shard = await (await fetch(`data/${entry.file}`)).json();
    checkVersion(manifest.feature_version, shard.feature_version);
    shards.set(entry.file, shard);
  }
  return shards.get(entry.file);
}

function gameCallout(game, found, side) {
  if (game.moved) {
    return (
      `<div class="callout"><b>${esc(gameTitle(game.ex))}</b>` +
      `<span class="meta">you are playing on from move ${entryMove(game.ex)}</span>` +
      `<details class="hintbox"><summary>Hint</summary>` +
      (game.ex.moves ? `<p class="moves" aria-label="the real game, from the position you started in">${movesHtml(game.ex.moves)}</p>` : "<p>This data has no notation for the game.</p>") +
      `</details>` +
      sourceHtml(game.ex.url) +
      `</div>`
    );
  }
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
  return (
    `<div class="callout"><b>${esc(gameTitle(game.ex))}</b>` +
    (game.ex.note ? `<span class="meta">${esc(game.ex.note)}</span>` : "") +
    `<span class="meta">${game.pattern ? "reached at move" : "endgame began at move"} ${entryMove(game.ex)}</span>` +
    `<details class="hintbox"><summary>Hint</summary>` +
    (game.ex.moves ? `<p class="moves" aria-label="the rest of the game">${movesHtml(game.ex.moves)}</p>` : "") +
    `<p>The tablebase says <b>${c.verdict}</b> for ${side}; ` +
    `${side} actually <b>${c.result}</b>, ${verdictText}.${sameText}` +
    (game.ex.flagged ? " A mistake was marked later in this endgame." : "") +
    `</p></details>` +
    sourceHtml(game.ex.url) +
    `</div>`
  );
}

/** Historic games with the position's piece set, the right-hand column under the board. */
function historyList(signature, coarse) {
  state.histList = historyMatches(state.library, signature, coarse, Infinity);
  if (!state.histList.length) return "";
  let h = `<p class="hint">World Championship games that reached this kind of ending; they are not part of the numbers above.</p><div class="gcards">`;
  state.histList.forEach((g, i) => {
    const src = sourceLink(g.url);
    h +=
      `<div class="gcard">${miniBoardHtml(g.fen)}<div class="gbody"><b>${esc(gameTitle(g))}</b>` +
      `<small>${esc(g.note || "")}${g.note ? " \u00b7 " : ""}move ${entryMove(g)}</small>` +
      `<div class="btns">${gameButtons(`data-hist="${i}"`)}` +
      (src ? ` <a href="${esc(src.href)}" target="_blank" rel="noopener">Source \u2197</a>` : "") +
      `</div></div></div>`;
  });
  return fold("history", "Historical games", state.histList.length, gameBox("Historical games", h + "</div>"));
}

/** Real games from the classes the numbers come from: the left-hand column. */
function gamesList(found) {
  state.gameList = exampleGames(found.classes, 6);
  if (!state.gameList.length) return "";
  let h = `<div class="gcards">`;
  state.gameList.forEach((g, i) => {
    const src = sourceLink(g.ex.url);
    h +=
      `<div class="gcard">${miniBoardHtml(g.ex.fen)}<div class="gbody"><b>${esc(gameTitle(g.ex))}</b>` +
      `<small>move ${entryMove(g.ex)}</small>` +
      `<div class="btns">${gameButtons(`data-game="${i}"`)}` +
      (src ? ` <a href="${esc(src.href)}" target="_blank" rel="noopener">${src.href.startsWith("https://lichess.org/") ? "Lichess" : "Source"} \u2197</a>` : "") +
      `</div></div></div>`;
  });
  return fold("real", "Real games", `${state.gameList.length} of ${found.games}`, gameBox("Real games", h + "</div>"));
}

/** The two columns under the board: real games on the left, historical games on the right. */
function historyColumns(real, a) {
  const history = historyList(a.signature, a.coarse);
  if (!real && !history) return "";
  const none = (id, title) => fold(id, title, 0, gameBox(title, `<p class="hint">No ${title.toLowerCase()} for this position.</p>`));
  return `<div>${real || none("real", "Real games")}</div><div>${history || none("history", "Historical games")}</div>`;
}

async function classify() {
  const seq = ++classifySeq;
  const fen = fenFromBoard(state.board, state.stm);
  $("fen").value = fen;
  if (state.game) {
    const same = placement(state.game.ex.fen) === placement(fen);
    if (state.mode === "play") state.game.moved = !same; // keep it: its hint shows how the real game went on
    else if (!same) state.game = null;
  }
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
    why = fold("board", "What the board shows", "", why);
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
    if (!entry) return setStatus(html + "<p>No games with this piece set in the dataset.</p>", historyColumns("", a));
    const shard = await loadShard(entry);
    if (seq !== classifySeq) return; // the position changed while the data was loading
    // Canonical white is the side with more material; coarse[0] says who is on move there.
    const [w, b] = a.signature.split("v");
    const who = w === b ? "the side to move" : a.coarse[0] === 0 ? "the side with more material (on move)" : "the side with less material (on move)";
    const found = levelledLookup(shard, a.coarse);
    if (!found) return setStatus(html + `<p class="hint">No game in the dataset for this piece set.</p>`, historyColumns("", a));
    // Top to bottom: what the position is, the loaded game, the named position (if any), the
    // answer (headline and numbers), the explanations folded away, and finally real games to try.
    html = head;
    if (state.game) html += gameCallout(state.game, found, side);
    html += named;
    let stats = "";
    const h = headline(found.classes);
    if (h) {
      const t = headlineText(h);
      stats += `<div class="headline ${t.tone}"><span class="big">${t.big}</span><span class="unit">${esc(t.unit)}</span><p>${esc(t.text)}</p></div>`;
    }
    const set = esc(describe(a.signature).toLowerCase());
    stats +=
      `<p class="basis">${found.thin ? '<span class="thin">Few games</span> ' : ""}` +
      `Based on <b>${found.games} game${found.games === 1 ? "" : "s"}</b> of ${set} with ${esc(found.level.label)}. Scored for ${who}.` +
      (found.thin ? ` Fewer than ${MIN_GAMES} games match, even after widening: treat as anecdotal.` : "") +
      `</p>`;
    for (const r of found.rows) {
      const marker = state.game && !state.game.moved && r.tablebase === VERDICT[state.game.tb] ? state.game.ex.human : null;
      stats +=
        `<div class="row"><div><b>Tablebase says: ${r.tablebase}</b> <small>${r.games} game${r.games === 1 ? "" : "s"}</small></div>` +
        bar(r.losses, r.draws, r.wins, marker) + "</div>";
    }
    stats += `<p class="legend"><span class="l">lost</span><span class="d">drew</span><span class="w">won</span></p>`;
    const count = `${found.thin ? "few: " : ""}${gamesCount(found.games)}`;
    html += fold("stats", "Tablebase statistics", count, stats) + why;
    setStatus(html, historyColumns(gamesList(found), a));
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
      `<p class="hint">A class groups similar positions.</p>`;
    classes.forEach((c, ci) => {
      const tags = describeClass(c.coarse, sig).map((t) => `<span class="chip">${esc(t)}</span>`).join("");
      h +=
        `<div class="crow">${miniBoardHtml(c.example_fen)}<div class="cbody"><div>${tags}</div>` +
        `<div><b>Tablebase says: ${VERDICT[c.tb]}</b> <small>${c.games} games${c.flagged ? ` · mistake marked in ${c.flagged}` : ""}</small></div>` +
        bar(c.human[0], c.human[1], c.human[2]) +
        `<div class="exs">${(c.examples ?? []).map((ex, ei) => `<div class="ex"><span>${esc(gameTitle(ex))}</span>${gameButtons(`data-cls="${ci}" data-ex="${ei}"`)}</div>`).join("")}</div>` +
        `</div></div>`;
    });
    $("classes").innerHTML = h;
    $("classes").scrollIntoView({ behavior: "smooth", block: "start" });
  } catch (e) {
    $("classes").innerHTML = `<p class="err">${esc(e.message)}</p>`;
  }
}

function showGame(game, play = false) {
  setTab("game");
  state.game = game;
  loadFen(game.ex.fen, true);
  if (play && state.mode !== "play") setMode("play"); // already playing: loadFen restarted from here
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
$("library").addEventListener("click", (e) => {
  if (e.target.closest("#alllib")) {
    state.showAllLibrary = true;
    return renderLibrary();
  }
  const b = e.target.closest("button[data-lib]");
  const g = b && state.libraryList[Number(b.dataset.lib)];
  if (g) showGame({ ex: g, tb: g.tb, library: true }, "play" in b.dataset);
});
$("named").addEventListener("click", (e) => {
  const b = e.target.closest("button[data-pat]");
  if (!b) return;
  const stat = patternStat(manifest.patterns, b.dataset.pat);
  const ex = stat?.examples[Number(b.dataset.ex)];
  if (ex) showGame({ ex, tb: ex.tb, pattern: b.dataset.pat }, "play" in b.dataset);
});
$("classes").addEventListener("click", (e) => {
  const b = e.target.closest("button[data-cls]");
  if (!b || !state.browse) return;
  const c = state.browse.classes[Number(b.dataset.cls)];
  showGame({ ex: c.examples[Number(b.dataset.ex)], tb: c.tb }, "play" in b.dataset);
});
$("gamecols").addEventListener("click", (e) => {
  const b = e.target.closest("button[data-game]");
  if (b) showGame(state.gameList[Number(b.dataset.game)], "play" in b.dataset);
  const hb = e.target.closest("button[data-hist]");
  const hg = hb && state.histList[Number(hb.dataset.hist)];
  if (hg) showGame({ ex: hg, tb: hg.tb, library: true }, "play" in hb.dataset);
});

// ---------- interaction ----------

function onSquare(idx) {
  if (state.mode === "play") return playClick(idx);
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
  if (state.mode === "play") {
    if (kind === "sq" && state.play && movesFrom(state.play, Number(v)).length) {
      state.sel = Number(v);
      playClick(to);
    }
    return;
  }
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
    if (state.mode === "play" && !startPlay()) {
      setMode("setup"); // the rules reject this position: show it for editing instead
    }
    changed();
    renderPlaybar();
    if (state.mode === "play") maybeEngineMove();
  } catch (err) {
    setStatus(`<p class="err">Could not read that FEN: ${esc(err.message)}</p>`);
  }
}

// ---------- playing ----------

/** Begin a game from the position on the board; false (and a message) when the rules reject it. */
function startPlay() {
  stopEngine();
  const g = newGame(engine, fenFromBoard(state.board, state.stm));
  if (g.error) {
    showModeError(`This position cannot be played: ${g.error}.`);
    return false;
  }
  showModeError("");
  state.play = g;
  state.sel = null;
  state.last = null;
  state.promo = null;
  return true;
}

function showModeError(text) {
  const el = $("moderr");
  el.textContent = text;
  el.hidden = !text;
}

function setMode(mode) {
  if (mode === "play") {
    const bad = problem(state.board);
    if (bad) return showModeError(bad);
    if (!startPlay()) return;
  } else {
    state.play = null;
    state.sel = null;
    state.last = null;
    state.promo = null;
  }
  if (mode === "setup") stopEngine();
  state.mode = mode;
  state.picked = null;
  document.body.classList.toggle("play", mode === "play");
  $("mode-setup").setAttribute("aria-pressed", String(mode === "setup"));
  $("mode-play").setAttribute("aria-pressed", String(mode === "play"));
  $("stm").disabled = mode === "play";
  $("clear").disabled = mode === "play";
  $("playbar").hidden = mode !== "play";
  renderBoard();
  renderPlaybar();
  classify();
  maybeEngineMove();
}

/** Put the position of the game on the board, after a move or a take-back. */
function syncFromPlay() {
  const g = state.play;
  const p = boardFromFen(current(g).fen);
  state.board = p.board;
  state.stm = p.stm;
  $("stm").value = p.stm;
  const last = g.moves[g.moves.length - 1];
  state.last = last ? { from: last.from, to: last.to } : null;
  state.sel = null;
  state.promo = null;
  changed();
  renderPlaybar();
  maybeEngineMove();
}

function doMove(m) {
  state.play = play(engine, state.play, m);
  syncFromPlay();
}

function playClick(idx) {
  const g = state.play;
  if (!g || outcome(g).over || thinking || engineToMove()) return;
  if (state.sel !== null) {
    const choices = movesFrom(g, state.sel).filter((m) => m.to === idx);
    if (choices.length === 1) return doMove(choices[0]);
    if (choices.length > 1) {
      state.promo = choices; // the same squares, one move per piece to promote to
      renderBoard();
      return renderPlaybar();
    }
  }
  state.promo = null;
  state.sel = idx !== state.sel && movesFrom(g, idx).length ? idx : null;
  renderBoard();
  renderPlaybar();
}

function renderPlaybar() {
  const g = state.play;
  if (state.mode !== "play" || !g) return;
  const o = outcome(g);
  const el = $("pstatus");
  el.textContent = thinking ? "Stockfish is thinking\u2026" : o.text;
  el.className = `pstatus${o.over ? " over" : current(g).check ? " check" : ""}${thinking ? " thinking" : ""}`;
  $("undo").disabled = !g.moves.length;
  $("restart").disabled = !g.moves.length;
  $("plist").innerHTML = notation(g)
    .map((r) => `<li><span class="no">${r.no}.</span> <span>${r.white === null ? "\u2026" : esc(r.white)}</span> <span>${r.black === null ? "" : esc(r.black)}</span></li>`)
    .join("");
  const promo = $("promo");
  promo.hidden = !state.promo;
  if (state.promo) {
    const white = state.stm === "w";
    const letter = { 5: "Q", 4: "R", 3: "B", 2: "N" };
    promo.innerHTML =
      `<span>Promote to</span>` +
      state.promo
        .map((m, i) => `<button type="button" class="tool" data-promo="${i}" title="${esc(m.san)}">${pieceImg(white ? letter[m.promo] : letter[m.promo].toLowerCase())}</button>`)
        .join("");
  }
}

$("mode-setup").addEventListener("click", () => state.mode !== "setup" && setMode("setup"));
$("mode-play").addEventListener("click", () => state.mode !== "play" && setMode("play"));
$("undo").addEventListener("click", () => {
  stopEngine();
  let g = undo(state.play);
  // Against Stockfish a take-back returns to the human's turn: its reply goes too.
  while (state.opp && g.moves.length && sideToMove(g) === state.opp) g = undo(g);
  state.play = g;
  syncFromPlay();
});
$("restart").addEventListener("click", () => {
  stopEngine();
  state.play = newGame(engine, state.play.positions[0].fen);
  syncFromPlay();
});
$("editfrom").addEventListener("click", () => setMode("setup"));
$("promo").addEventListener("click", (e) => {
  const b = e.target.closest("button[data-promo]");
  if (b && state.promo) doMove(state.promo[Number(b.dataset.promo)]);
});

// ---------- the computer opponent ----------

const engineToMove = () =>
  state.mode === "play" && !!state.opp && !!state.play && !outcome(state.play).over && sideToMove(state.play) === state.opp;

/** Forget any search in progress (its answer, if it comes, is dropped). */
function stopEngine() {
  engineSeq++;
  thinking = false;
  opponent?.cancel();
}

const levelOf = () => LEVELS.find((l) => l.id === state.level) ?? LEVELS[2];

/** If it is Stockfish's turn, start it if needed, ask for a move and play it. */
async function maybeEngineMove() {
  if (!engineToMove()) return;
  const seq = ++engineSeq;
  thinking = true;
  renderPlaybar();
  try {
    if (!opponent) {
      opponent = new Opponent();
      $("oppstatus").textContent = "Loading Stockfish\u2026";
      await opponent.start();
      await opponent.setLevel(levelOf());
      $("oppstatus").textContent = "";
    }
  } catch (err) {
    opponent?.stop();
    opponent = null;
    state.opp = "";
    $("opp").value = "";
    thinking = false;
    $("oppstatus").textContent = "";
    showModeError(`Stockfish could not be started: ${err.message}. You can still play both sides.`);
    return renderPlaybar();
  }
  if (seq !== engineSeq) return; // the position changed while the engine was loading
  const answer = usableMove(await opponent.bestMove(positionCommand(state.play), levelOf().movetime));
  if (seq !== engineSeq) return; // taken back, restarted or switched off meanwhile
  thinking = false;
  const m = answer && moveFromUci(state.play, answer);
  if (!m) {
    if (answer) showModeError(`Stockfish answered ${answer}, which the rules do not allow.`);
    return renderPlaybar();
  }
  doMove(m);
}

$("level").innerHTML = LEVELS.map((l) => `<option value="${l.id}"${l.id === state.level ? " selected" : ""}>${esc(l.label)}</option>`).join("");
$("opp").addEventListener("change", (e) => {
  state.opp = e.target.value;
  if (state.opp) {
    state.flipped = state.opp === "w"; // the human sits at the bottom
    renderBoard();
  }
  stopEngine();
  renderPlaybar();
  maybeEngineMove();
});
$("level").addEventListener("change", async (e) => {
  state.level = e.target.value;
  stopEngine();
  if (opponent) {
    try {
      await opponent.setLevel(levelOf());
    } catch (err) {
      showModeError(`Could not change the level: ${err.message}.`);
    }
  }
  renderPlaybar();
  maybeEngineMove();
});

// ---------- start ----------

async function init() {
  $("preset").innerHTML =
    '<option value="">Example positions…</option>' +
    [...new Set(PRESETS.map((p) => p.group))]
      .map(
        (g) =>
          `<optgroup label="${esc(g)}">` +
          PRESETS.map((p, i) => (p.group === g ? `<option value="${i}">${esc(p.name)}</option>` : "")).join("") +
          "</optgroup>"
      )
      .join("");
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
    // Games that play on into fewer pieces are filed under those piece sets too, so the shards'
    // counts add up to more than the number of games.
    const games = manifest.distinct_games ?? manifest.shards.reduce((n, s) => n + s.games, 0);
    $("dataset").textContent = `${manifest.shards.length} piece sets, ${games} games · ${manifest.sources.join(", ")}`;
    renderSets();
    renderNamed();
    try {
      state.library = await loadLibrary();
    } catch (e) {
      state.library = [];
      $("library").innerHTML = `<p class="hint">${esc(e.message)}</p>`;
    }
    renderLibrary();
    setTab(tabFromHash(location.hash)); // a #history link works once the library is there
  } catch (e) {
    manifest = undefined;
    $("dataset").textContent = "no dataset available";
    $("sets").innerHTML = `<p class="hint">${esc(e.message)}</p>`;
  }
  classify();
}

init().catch((e) => setStatus(`<p class="err">${esc(e.message)}</p>`));
