// Pure helpers (no DOM) that turn data into words: what a class is, and how one real game
// compares with the class it belongs to.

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

/** Move number (full moves) at which the endgame began, from plies played. */
export const entryMove = (ex) => Math.floor(ex.entry / 2) + 1;

/** One-line title for a game. */
export function gameTitle(ex) {
  const who = ex.white && ex.black ? `${ex.white} – ${ex.black}` : "Game";
  return ex.event ? `${who} (${ex.event})` : who;
}
