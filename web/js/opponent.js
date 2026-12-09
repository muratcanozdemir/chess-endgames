// The computer opponent: Stockfish (WebAssembly, in a Web Worker) driven over UCI.
// Only the lite, single-threaded build is used: it needs no special server headers.

export const ENGINE_URL = "vendor/stockfish/stockfish-19-lite-single.js";

/** Playing strengths. `skill` is Stockfish's Skill Level (0-20); `elo` limits strength by rating. */
export const LEVELS = [
  { id: "beginner", label: "Beginner", skill: 0, movetime: 150 },
  { id: "casual", label: "Casual", skill: 6, movetime: 300 },
  { id: "club", label: "Club player", elo: 1700, movetime: 600 },
  { id: "strong", label: "Strong", elo: 2300, movetime: 1000 },
  { id: "max", label: "Maximum", movetime: 1500 },
];

export class Opponent {
  constructor(url = ENGINE_URL) {
    this.url = url;
    this.worker = null;
    this.waiting = []; // {test, resolve}: waits for a line from the engine
    this.search = null; // resolve function of the search in progress
    this.skip = 0; // best-move lines still to come from searches that were stopped
  }

  /** Start the engine; resolves when it answers, rejects when it does not. */
  async start() {
    if (this.worker) return;
    const worker = new Worker(this.url);
    this.worker = worker;
    worker.onmessage = (e) => this.onLine(String(e.data));
    const failed = new Promise((_, reject) => {
      worker.onerror = (e) => reject(new Error(e.message || "the engine could not be loaded"));
    });
    const ready = async () => {
      this.send("uci");
      await this.until((l) => l === "uciok");
      this.send("isready");
      await this.until((l) => l === "readyok");
    };
    try {
      await Promise.race([
        ready(),
        failed,
        new Promise((_, reject) => setTimeout(() => reject(new Error("the engine did not answer in time")), 30000)),
      ]);
    } catch (err) {
      this.stop();
      throw err;
    }
  }

  send(line) {
    this.worker?.postMessage(line);
  }

  until(test) {
    return new Promise((resolve) => this.waiting.push({ test, resolve }));
  }

  onLine(line) {
    const w = this.waiting.findIndex((x) => x.test(line));
    if (w >= 0) {
      const [{ resolve }] = this.waiting.splice(w, 1);
      return resolve(line);
    }
    if (line.startsWith("bestmove")) {
      if (this.skip > 0) return void this.skip--; // the answer to a search that was stopped
      const resolve = this.search;
      this.search = null;
      resolve?.(line.split(/\s+/)[1] ?? null);
    }
  }

  /** Set how strongly it plays. */
  async setLevel(level) {
    const opt = (name, value) => this.send(`setoption name ${name} value ${value}`);
    opt("Skill Level", level.skill ?? 20);
    opt("UCI_LimitStrength", level.elo ? "true" : "false");
    if (level.elo) opt("UCI_Elo", level.elo);
    this.send("isready");
    await this.until((l) => l === "readyok");
  }

  /** Ask for a move: resolves with the move in UCI form, or null when cancelled or none exists. */
  bestMove(positionCommand, movetime) {
    this.cancel();
    return new Promise((resolve) => {
      this.search = resolve;
      this.send(positionCommand);
      this.send(`go movetime ${movetime}`);
    });
  }

  /** Abandon the search in progress, if any; its answer is dropped. */
  cancel() {
    if (!this.search) return;
    const resolve = this.search;
    this.search = null;
    this.skip++;
    this.send("stop");
    resolve(null);
  }

  /** Shut the engine down. */
  stop() {
    this.worker?.terminate();
    this.worker = null;
    this.search = null;
    this.waiting = [];
    this.skip = 0;
  }
}

/** A move chosen by the engine: `(none)` and an empty answer mean there is none. */
export const usableMove = (m) => (m && m !== "(none)" ? m : null);
