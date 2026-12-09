// Pure data logic (no DOM): find the classes for an analysed position in a shard.
export function matchClasses(shard, features) {
  return shard.classes.filter((c) => c.features.every((v, i) => v === features[i]));
}

const TB = ["loss", "draw", "win"];

/** Summarise matching classes: per tablebase result, human W/D/L from the side to move's view. */
export function summarise(classes) {
  return classes
    .map((c) => ({
      tablebase: TB[c.tb],
      games: c.games,
      losses: c.human[0],
      draws: c.human[1],
      wins: c.human[2],
      example: c.example_fen,
    }))
    .sort((a, b) => b.games - a.games);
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

/** Merge all classes of a shard into one row per tablebase result (coarse, piece-set wide). */
export function byTablebase(classes) {
  const rows = [0, 1, 2].map((tb) => ({ tablebase: TB[tb], games: 0, losses: 0, draws: 0, wins: 0, example: "" }));
  for (const c of classes) {
    const r = rows[c.tb];
    r.games += c.games;
    r.losses += c.human[0];
    r.draws += c.human[1];
    r.wins += c.human[2];
    r.example ||= c.example_fen;
  }
  return rows.filter((r) => r.games).sort((a, b) => b.games - a.games);
}
