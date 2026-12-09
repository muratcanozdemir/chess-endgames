// Pure data logic (no DOM): find statistics for an analysed position in a shard.
//
// A shard holds classes keyed by (tablebase result, coarse key). The coarse key has 9 entries
// (see COARSE_NAMES in the manifest): 0 stm, 1 opposition, 2-3 rule-of-square verdicts, 4-5 pawn
// rank bands, 6-7 file types, 8 king distance band.

const TB = ["loss", "draw", "win"];

/**
 * Lookup levels, from most to least specific. Each keeps only the classes that agree with the
 * position on the listed coarse-key entries (all of them belong to the same piece set already).
 */
export const LEVELS = [
  { id: "exact", keys: [0, 1, 2, 3, 4, 5, 6, 7, 8], label: "this exact class (same structure and side to move)" },
  { id: "race", keys: [0, 1, 2, 3], label: "the same side to move, opposition and pawn-race outcome" },
  { id: "stm", keys: [0], label: "the same side to move" },
  { id: "set", keys: [], label: "any side to move" },
];

/** Fewer games than this are shown, but flagged as thin. */
export const MIN_GAMES = 30;

export function matchLevel(classes, coarse, keys) {
  return classes.filter((c) => keys.every((k) => c.coarse[k] === coarse[k]));
}

/** One row per tablebase result (loss/draw/win for the side to move), merged over `classes`. */
export function byTablebase(classes) {
  const rows = [0, 1, 2].map((tb) => ({ tablebase: TB[tb], games: 0, losses: 0, draws: 0, wins: 0, flagged: 0, example: "" }));
  for (const c of classes) {
    const r = rows[c.tb];
    r.games += c.games;
    r.losses += c.human[0];
    r.draws += c.human[1];
    r.wins += c.human[2];
    r.flagged += c.flagged ?? 0;
    r.example ||= c.example_fen;
  }
  return rows.filter((r) => r.games).sort((a, b) => b.games - a.games);
}

/**
 * Pick the most specific level with at least `min` games; otherwise the level with the most
 * games, marked `thin`. Returns null if the shard has no game at all.
 */
export function levelledLookup(shard, coarse, min = MIN_GAMES) {
  let best = null;
  for (const level of LEVELS) {
    const classes = matchLevel(shard.classes, coarse, level.keys);
    const games = classes.reduce((n, c) => n + c.games, 0);
    if (games >= min) return { level, games, classes, rows: byTablebase(classes), thin: false };
    if (games > 0 && (!best || games > best.games)) best = { level, games, classes, rows: byTablebase(classes), thin: true };
  }
  return best;
}

/** Refuse data produced by a different feature function than the loaded module. */
export function checkVersion(moduleVersion, dataVersion) {
  if (moduleVersion !== dataVersion) {
    throw new Error(
      `feature version mismatch: module ${moduleVersion}, data ${dataVersion}. ` +
        `Refusing to show possibly wrong classes.`
    );
  }
}
