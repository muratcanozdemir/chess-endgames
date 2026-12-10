// Pure helpers (no DOM) that turn data into words: what a class is, and how one real game
// compares with the class it belongs to.

import { squareName } from "./board.js";

export const WORD = ["lost", "drew", "won"]; // for the side to move
export const VERDICT = ["loss", "draw", "win"];
const SCORE = [0, 0.5, 1];

/** Score (0, 0.5, 1) as a whole-number percentage. */
export const pct = (x) => `${Math.round(100 * x)}%`;

const BAND = ["", "ranks 1-2", "ranks 3-4", "ranks 5-6"];
const KK = ["kings close (2 apart or less)", "kings 3-4 apart", "kings far apart (5+)"];

/**
 * Short plain-words tags describing a class from its coarse key (see COARSE_NAMES):
 * 0 stm, 1 opposition, 2-3 rule-of-square verdicts, 4-5 pawn rank bands, 6-7 file types, 8 king band.
 * Canonical "white" is the side with more material; with equal material the labels are neutral.
 */
export function describeClass(coarse, signature) {
  const [w, b] = signature.split("v");
  const equal = w === b;
  const strong = equal ? "first side" : "stronger side";
  const weak = equal ? "second side" : "weaker side";
  const tags = [];
  tags.push(coarse[0] === 0 ? `${strong} to move` : `${weak} to move`);
  const pawn = (who, band, file, square) => {
    if (!band) return;
    let t = `${who} pawn on ${BAND[band]}`;
    if (file === 1) t += ", rook pawn";
    if (square === 1) t += ", outruns the king";
    if (square === 2) t += ", king can catch it";
    tags.push(t);
  };
  pawn(strong, coarse[4], coarse[6], coarse[2]);
  pawn(weak, coarse[5], coarse[7], coarse[3]);
  tags.push(KK[coarse[8]]);
  if (coarse[1]) tags.push("kings in opposition parity");
  return tags;
}

/** Plain words for how a game ended relative to what the tablebase said. */
export function compareGame(example, tb, row) {
  const promised = SCORE[tb];
  const got = SCORE[example.human];
  const kind = got < promised ? "dropped points" : got > promised ? "gained points" : "as the tablebase predicts";
  let same = null;
  if (row && row.games) {
    const n = [row.losses, row.draws, row.wins][example.human];
    same = { share: n / row.games, n, of: row.games };
  }
  return {
    kind,
    verdict: VERDICT[tb],
    result: WORD[example.human],
    same,
  };
}

/** Real games to show for classes, most instructive first (deviations from the tablebase). */
export function exampleGames(classes, limit = 6) {
  const out = [];
  for (const c of classes) for (const ex of c.examples ?? []) out.push({ ex, tb: c.tb, games: c.games });
  const key = ({ ex, tb }) => [ex.human === tb ? 1 : 0, ex.flagged ? 0 : 1, ex.url, ex.fen];
  out.sort((a, b) => {
    const ka = key(a);
    const kb = key(b);
    for (let i = 0; i < ka.length; i++) if (ka[i] !== kb[i]) return ka[i] < kb[i] ? -1 : 1;
    return 0;
  });
  return out.slice(0, limit);
}

/**
 * Historic games for a position's piece set, closest class first: those whose class key agrees
 * with `coarse` in the most entries, then the oldest. At most `limit`.
 */
export function historyMatches(library, signature, coarse, limit = 4) {
  const near = (g) => g.coarse.reduce((n, v, i) => n + (v === coarse[i] ? 1 : 0), 0);
  return library
    .filter((g) => g.signature === signature)
    .sort((a, b) => near(b) - near(a) || (a.date < b.date ? -1 : a.date > b.date ? 1 : 0) || (a.fen < b.fen ? -1 : 1))
    .slice(0, limit);
}

/** Move number (full moves) at which the endgame began, from plies played. */
export const entryMove = (ex) => Math.floor(ex.entry / 2) + 1;

/** Year from a PGN date such as `1927.09.17` or `1927.??.??`, or "" if there is none. */
export const gameYear = (date) => (typeof date === "string" && /^\d{4}/.test(date) ? date.slice(0, 4) : "");

/** One-line title for a game; historic games carry a date, so their year is shown. */
export function gameTitle(ex) {
  const who = ex.white && ex.black ? `${ex.white} – ${ex.black}` : "Game";
  const year = gameYear(ex.date);
  // Many event names already carry the year ("WCh 2023"): do not say it twice.
  const bits = [ex.event, year && !String(ex.event ?? "").includes(year) ? year : ""].filter(Boolean);
  return bits.length ? `${who} (${bits.join(", ")})` : who;
}

/** Where a game came from, as a link the page may open; `null` for anything it does not know. */
export function sourceLink(url) {
  if (typeof url !== "string") return null;
  if (url.startsWith("https://lichess.org/")) return { href: url, label: "Open the game on Lichess" };
  if (url.startsWith("https://pgnmentor.com/")) return { href: url, label: "Open the source file (PGN Mentor)" };
  return null;
}

// ---------- uncertainty ----------

const Z = 1.96; // 95 %

/** Wilson score interval, as fractions, for `k` of `n`; unlike +-sqrt it behaves at 0 and `n`. */
export function wilson(k, n) {
  if (!n) return [0, 1];
  const p = k / n;
  const z2 = (Z * Z) / n;
  const mid = (p + z2 / 2) / (1 + z2);
  const half = (Z / (1 + z2)) * Math.sqrt((p * (1 - p)) / n + z2 / (4 * n));
  return [Math.max(0, mid - half), Math.min(1, mid + half)];
}

/** The 95 % ranges of the lost / drew / won shares, in words. */
export function rangeText(l, d, w) {
  const n = l + d + w;
  if (!n) return "";
  const range = (k) => wilson(k, n).map((x) => Math.round(100 * x)).join("\u2013") + "%";
  return `95% range: lost ${range(l)} \u00B7 drew ${range(d)} \u00B7 won ${range(w)}`;
}

// ---------- headline: how many points did players give away? ----------

/**
 * Average score (0 loss, 0.5 draw, 1 win) the tablebase promised the side to move versus the
 * score players actually got, over the given classes. `margin` is the half-width of the 95 %
 * interval of the gap, taken per game; two imagined games half a point above and two below the
 * promise keep it from being zero when a handful of games all went alike.
 */
export function headline(classes) {
  let n = 0;
  let promised = 0;
  let got = 0;
  let sum = 0; // of (score - promised) per game
  let squares = 1; // the four imagined games: 4 x 0.5^2
  for (const c of classes) {
    c.human.forEach((k, result) => {
      const diff = SCORE[result] - SCORE[c.tb];
      sum += k * diff;
      squares += k * diff * diff;
    });
    n += c.games;
    promised += c.games * SCORE[c.tb];
    got += 0.5 * c.human[1] + c.human[2];
  }
  if (!n) return null;
  const m = n + 4;
  const margin = Z * Math.sqrt(Math.max(0, squares / m - (sum / m) ** 2) / m);
  return { n, promised: promised / n, got: got / n, gap: (got - promised) / n, margin };
}

/** Words for a headline: a big number plus a sentence. */
export function headlineText(h) {
  const pts = Math.round(100 * h.gap);
  const signed = (x) => (x > 0 ? `+${x}` : x < 0 ? `\u2212${-x}` : "0");
  const margin = h.margin ?? 0;
  const range = h.margin === undefined ? "" : ` 95% range of the gap: ${signed(Math.round(100 * (h.gap - margin)))} to ${signed(Math.round(100 * (h.gap + margin)))}.`;
  const both = `Players scored ${pct(h.got)} of the points; the tablebase promised ${pct(h.promised)}.${range}`;
  if (pts === 0) return { tone: "even", big: "\u00B10", unit: "points per 100 games", text: `${both} They matched perfect play.` };
  const sign = pts < 0 ? "\u2212" : "+";
  const unit = pts < 0 ? "points per 100 games vs perfect play" : "points per 100 games vs the tablebase";
  // A gap of one or two points is within what a handful of games can move; do not shout about it.
  if (Math.abs(pts) <= 2) return { tone: "even", big: `${sign}${Math.abs(pts)}`, unit, text: `${both} Close to perfect play.` };
  if (Math.abs(h.gap) <= margin)
    return { tone: "even", big: `${sign}${Math.abs(pts)}`, unit, text: `${both} Too few games to tell this apart from perfect play.` };
  if (pts < 0) return { tone: "lost", big: `${sign}${-pts}`, unit, text: both };
  return { tone: "gained", big: `${sign}${pts}`, unit, text: `${both} Opponents went wrong more often than the tablebase assumes.` };
}

// ---------- overlays: what to look at on the board ----------

const file = (i) => i % 8;
const rank = (i) => Math.floor(i / 8);
const cheb = (a, b) => Math.max(Math.abs(file(a) - file(b)), Math.abs(rank(a) - rank(b)));

/**
 * Which squares to tint and where to draw the line between the kings, from the `explain` object
 * the WASM module returns (squares are rank*8+file, a1 = 0). Pure; the page only paints it.
 * `flipped` says whether Black is at the bottom.
 */
export function overlayModel(explain, flipped = false) {
  const marks = new Map(); // square -> list of css classes
  const add = (sq, cls) => marks.set(sq, [...(marks.get(sq) ?? []), cls]);
  for (const p of explain.pawns) {
    const dir = p.black ? -1 : 1;
    for (let sq = 0; sq < 64; sq++) if (cheb(sq, p.promo) <= p.reach) add(sq, p.caught ? "zone-caught" : "zone");
    for (let r = rank(p.sq) + dir; r !== rank(p.promo); r += dir) add(r * 8 + file(p.sq), "path"); // the promotion square has its own mark
    add(p.promo, "promo");
  }
  const centre = (sq) => ({
    x: (flipped ? 7 - file(sq) : file(sq)) + 0.5,
    y: (flipped ? rank(sq) : 7 - rank(sq)) + 0.5,
  });
  const a = centre(explain.kings[0]);
  const b = centre(explain.kings[1]);
  const line = { x1: a.x, y1: a.y, x2: b.x, y2: b.y, label: String(explain.king_dist) };
  return { marks, line };
}

const colour = (black) => (black ? "Black" : "White");

/** Plain sentences that say what the overlays on the board mean. */
export function explainLines(explain, sideToMoveBlack, otherPieces = false) {
  const out = [];
  for (const p of explain.pawns) {
    const defender = colour(!p.black);
    const tempo = (p.black ? !sideToMoveBlack : sideToMoveBlack) ? " (the defender is on move, which counts as one extra step)" : "";
    out.push(
      `${colour(p.black)}'s pawn on ${squareName(p.sq)} needs ${p.steps} move${p.steps === 1 ? "" : "s"} to reach ${squareName(p.promo)}. ` +
        (p.caught
          ? `The ${defender} king is inside the shaded square${tempo}, so it can catch the pawn.`
          : `The ${defender} king is outside the shaded square${tempo}, so the pawn runs.`) +
        (otherPieces ? " This counts only the kings and the pawn; the other pieces on the board can change it." : ""),
    );
  }
  out.push(
    `The kings are ${explain.king_dist} step${explain.king_dist === 1 ? "" : "s"} apart` +
      (explain.opposition ? ", an even distance on both axes: the opposition pattern, where the side that must move usually has to give way." : "."),
  );
  return out;
}

// ---------- named positions (Lucena, Philidor, Vancura) ----------

/** Words for the named positions the module can recognise; written for this page. */
export const PATTERN_INFO = {
  lucena: {
    title: "Lucena position",
    textbook: "The side with the pawn wins.",
    idea:
      "The pawn (not on the a- or h-file) stands on the 7th rank with its own king on the queening square in front of it. " +
      "The defending king is cut off by the attacking rook along a file, and the defending rook is on the far side of the pawn. " +
      "The winning method is the \u201Cbridge\u201D: the attacking rook goes to the 4th rank to shelter the king from checks.",
  },
  philidor: {
    title: "Philidor position",
    textbook: "The defender draws.",
    idea:
      "The defending king sits on the pawn's queening square or next to it, and the defending rook holds the 6th rank (counted from the pawn's side), " +
      "so the attacking king cannot advance. If the pawn reaches that rank the rook drops back and gives checks from behind.",
  },
  vancura: {
    title: "Van\u010Dura position",
    textbook: "The defender draws.",
    idea:
      "A rook pawn on the 6th rank with the attacking rook in front of it. The defending rook attacks the pawn from the side, " +
      "while the defending king stays on the 7th rank, far from the pawn, near the opposite corner.",
  },
  "key-squares": {
    title: "Key squares",
    textbook: "The side with the pawn wins.",
    idea:
      "Squares ahead of the pawn that its own king only has to reach: from there the pawn promotes whoever is to move. " +
      "For a pawn on its 2nd to 4th rank they are the three squares two ranks in front of it; on the 5th and 6th rank, " +
      "the squares on the next two ranks; on the 7th, the squares touching it on the 7th and 8th ranks. " +
      "Rook pawns are left out, because the edge changes the rule.",
  },
  "runaway-pawn": {
    title: "Runaway pawn (rule of the square)",
    textbook: "The side with the pawn wins.",
    idea:
      "Draw a square from the pawn to the last rank. If the defending king cannot step into it (counting its move if it is its turn), " +
      "it can never catch the pawn, and the pawn simply walks to promotion.",
  },
  "rook-pawn-corner": {
    title: "Rook pawn: the king in front",
    textbook: "The defender draws.",
    idea:
      "With only a king and a rook pawn, the defending king on the pawn's file in front of it, or next to the queening square, " +
      "cannot be driven away, so the pawn never gets through. An exception is rare in practice: the defender must reach the corner in time.",
  },
  "wrong-bishop": {
    title: "Wrong-coloured bishop",
    textbook: "The defender draws.",
    idea:
      "A bishop that does not control the pawn's queening square, together with a rook pawn, cannot force the defending king out of the corner. " +
      "The defending king in or next to that corner holds a fortress, even a piece up.",
  },
};

/**
 * The rest of a game as HTML: the notation text from the data, escaped, with mistakes (`?`, `??`)
 * marked and the commentary in `{...}` set apart. Older data has no notation: returns "".
 */
export function movesHtml(text) {
  if (typeof text !== "string" || !text) return "";
  const esc = (s) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));
  return text
    .split(/(\{[^}]*\})/)
    .map((part) =>
      part.startsWith("{")
        ? `<span class="cm">${esc(part)}</span>`
        : esc(part).replace(/(\S*\?{1,2})(?=\s|$)/g, '<span class="blunder">$1</span>'),
    )
    .join("");
}

/** The manifest entry for a named position, or null when no game reached it. */
export function patternStat(patterns, name) {
  const p = (patterns ?? []).find((x) => x.name === name);
  return p && p.games > 0 ? p : null;
}
