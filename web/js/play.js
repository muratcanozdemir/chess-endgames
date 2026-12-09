// Playing a position out. All the chess rules live in the WASM module (`engine.legal`); this
// file only keeps the game: the positions reached, the moves made, and when the game is over.
// The functions are pure (they return a new game) so they can be tested without a browser.

/** The parts of a FEN that identify a position for repetition: pieces, side to move, en passant. */
const repKey = (fen) => {
  const f = fen.split(" ");
  return `${f[0]} ${f[1]} ${f[3] ?? "-"}`;
};

/** Start a game from a FEN. Returns `{error}` when the rules reject the position. */
export function newGame(engine, fen) {
  const r = engine.legal(fen);
  if (!r.ok) return { error: r.error };
  return { positions: [r], moves: [] };
}

/** The position now on the board: `{fen, check, status, moves}` from `engine.legal`. */
export const current = (game) => game.positions[game.positions.length - 1];

/** Legal moves starting on a square. */
export const movesFrom = (game, from) => current(game).moves.filter((m) => m.from === from);

/** Play one of the current position's legal moves. */
export function play(engine, game, move) {
  const next = engine.legal(move.fen);
  if (!next.ok) return game;
  return {
    positions: [...game.positions, next],
    moves: [...game.moves, { san: move.san, from: move.from, to: move.to, promo: move.promo }],
  };
}

/** Take back the last move (and return the game unchanged when there is none). */
export function undo(game) {
  if (!game.moves.length) return game;
  return { positions: game.positions.slice(0, -1), moves: game.moves.slice(0, -1) };
}

/** How many times the current position has occurred (the first time counts). */
export function occurrences(game) {
  const k = repKey(current(game).fen);
  return game.positions.filter((p) => repKey(p.fen) === k).length;
}

/** Who is to move: "w" or "b". */
export const sideToMove = (game) => current(game).fen.split(" ")[1];

/**
 * Whether the game has ended, and how, in words.
 * `result` is "white", "black" or "draw" when over, otherwise null.
 */
export function outcome(game) {
  const c = current(game);
  const stm = sideToMove(game);
  const loser = stm === "w" ? "White" : "Black";
  const winner = stm === "w" ? "Black" : "White";
  if (c.status === "checkmate") return { over: true, result: winner.toLowerCase(), text: `Checkmate. ${winner} wins.` };
  if (c.status === "stalemate") return { over: true, result: "draw", text: `Stalemate: ${loser} has no legal move but is not in check. A draw.` };
  if (c.status === "insufficient") return { over: true, result: "draw", text: "Draw: neither side has enough material to checkmate." };
  if (c.status === "fifty") return { over: true, result: "draw", text: "Draw: 50 moves without a capture or a pawn move." };
  if (occurrences(game) >= 3) return { over: true, result: "draw", text: "Draw: the same position has occurred three times." };
  const who = stm === "w" ? "White" : "Black";
  return { over: false, result: null, text: c.check ? `${who} is in check.` : `${who} to move.` };
}

/** The moves as numbered rows: `[{no, white, black}]` (a missing side is null), for display. */
export function notation(game) {
  const f = game.positions[0].fen.split(" ");
  let no = Number(f[5]) || 1;
  let blackFirst = f[1] === "b";
  const rows = [];
  let row = null;
  for (const m of game.moves) {
    if (blackFirst || !row || row.black !== null) {
      row = { no, white: null, black: null };
      rows.push(row);
    }
    if (blackFirst) {
      row.black = m.san;
      blackFirst = false;
      no += 1;
      row = null;
      continue;
    }
    if (row.white === null) row.white = m.san;
    else {
      row.black = m.san;
      no += 1;
      row = null;
    }
  }
  return rows;
}

// ---- talking to a UCI engine ----

const FILES = "abcdefgh";
const PROMO_LETTER = { 2: "n", 3: "b", 4: "r", 5: "q" };

/** A square index as UCI names it: `e4`. */
export const squareUci = (sq) => FILES[sq % 8] + (Math.floor(sq / 8) + 1);

/** A move as UCI writes it: `e2e4`, `e7e8q`. */
export const uciOf = (m) => squareUci(m.from) + squareUci(m.to) + (PROMO_LETTER[m.promo] ?? "");

/**
 * The UCI `position` command for the game so far: its first position and every move played, so
 * that the engine knows the history (repetitions) as well as the board.
 */
export function positionCommand(game) {
  const moves = game.moves.map(uciOf).join(" ");
  return `position fen ${game.positions[0].fen}${moves ? ` moves ${moves}` : ""}`;
}

/** The legal move in the current position that an engine's answer (`e7e8q`) means, or null. */
export const moveFromUci = (game, uci) => current(game).moves.find((m) => uciOf(m) === uci) ?? null;
