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
