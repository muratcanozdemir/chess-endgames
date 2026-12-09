// Pure board logic (no DOM). Board = array of 64 entries, index = rank * 8 + file, a1 = 0.
// Each entry is a FEN piece letter ("P", "n", ...) or null.

/** Path of the SVG for a FEN piece letter ("K" white king, "n" black knight, ...). */
export function pieceSrc(piece) {
  return `pieces/${piece === piece.toUpperCase() ? "w" : "b"}${piece.toUpperCase()}.svg`;
}

/**
 * Example positions for the dropdown, in groups. Every one has enough real games to show: with the
 * 24 months of data built in November 2026, each is in a class of at least 30 games (`node
 * tests/presets_check.mjs <data dir>` checks this against a built dataset). The classic ones are
 * textbook positions; the others are real positions from the games: the one that shows a named
 * position, and the most common class of a piece set.
 */
export const PRESETS = [
  { group: "Classic positions", name: "Lucena (rook + pawn)", fen: "1K1k4/1P6/8/8/8/8/r7/2R5 w - - 0 1" },
  { group: "Classic positions", name: "Philidor defence", fen: "4k3/R7/3r4/3P4/4K3/8/8/8 w - - 0 1" },
  { group: "Classic positions", name: "Opposition (king + pawn)", fen: "8/8/8/4k3/8/4K3/4P3/8 w - - 0 1" },
  { group: "Classic positions", name: "Bishop + knight mate", fen: "8/8/8/4k3/8/2K5/8/5BN1 w - - 0 1" },
  { group: "Classic positions", name: "Rook vs pawn", fen: "8/5k2/8/8/3K4/8/4p3/7R w - - 0 1" },
  { group: "Named positions, from real games", name: "Vančura position", fen: "7R/k7/1r4KP/8/8/8/8/8 w - - 0 1" },
  { group: "Named positions, from real games", name: "Key squares (king + pawn)", fen: "7k/8/5K2/8/6P1/8/8/8 w - - 0 1" },
  { group: "Named positions, from real games", name: "Runaway pawn (king + pawn)", fen: "8/8/8/8/6K1/4kp2/8/8 b - - 0 1" },
  { group: "Named positions, from real games", name: "Rook pawn: the corner draw", fen: "8/8/8/7p/8/6k1/8/6K1 b - - 0 1" },
  { group: "Named positions, from real games", name: "Wrong bishop (rook pawn)", fen: "8/8/8/8/p4k2/1b6/1K6/8 b - - 0 1" },
  { group: "A typical position, by piece set", name: "2 pawns vs pawn", fen: "8/8/7p/6p1/6P1/4K2k/8/8 w - - 0 1" },
  { group: "A typical position, by piece set", name: "Pawn vs pawn", fen: "8/5p2/7K/4k3/6P1/8/8/8 b - - 0 1" },
  { group: "A typical position, by piece set", name: "2 pawns vs king", fen: "8/4k3/8/8/6PK/7P/8/8 b - - 0 1" },
  { group: "A typical position, by piece set", name: "Rook vs rook", fen: "8/8/4k3/8/5R1r/5K2/8/8 b - - 0 1" },
  { group: "A typical position, by piece set", name: "Rook + pawn vs king", fen: "6k1/3KR3/8/4P3/8/8/8/8 b - - 0 1" },
  { group: "A typical position, by piece set", name: "Rook + pawn vs pawn", fen: "8/8/8/1kp5/4RK2/1P6/8/8 b - - 0 1" },
  { group: "A typical position, by piece set", name: "Bishop + pawn vs king", fen: "8/8/8/4k3/3P4/4KB2/8/8 b - - 0 1" },
  { group: "A typical position, by piece set", name: "Bishop + pawn vs pawn", fen: "8/8/7K/4k1pB/6P1/8/8/8 b - - 0 1" },
  { group: "A typical position, by piece set", name: "Bishop + pawn vs bishop", fen: "8/5k2/8/6PK/8/2b1B3/8/8 b - - 0 1" },
  { group: "A typical position, by piece set", name: "Queen vs king", fen: "4K3/6k1/4q3/8/8/8/8/8 w - - 0 1" },
  { group: "A typical position, by piece set", name: "Queen + pawn vs king", fen: "8/6K1/8/8/5k1Q/8/6P1/8 b - - 0 1" },
  { group: "A typical position, by piece set", name: "Queen vs pawn", fen: "8/4K3/8/8/5k2/3Q2p1/8/8 b - - 0 1" },
  { group: "A typical position, by piece set", name: "Knight + pawn vs king", fen: "8/8/8/1p2k3/1n6/3K4/8/8 w - - 0 1" },
  { group: "A typical position, by piece set", name: "Knight + pawn vs knight", fen: "8/5k2/6N1/5nP1/4K3/8/8/8 b - - 0 1" },
  { group: "A typical position, by piece set", name: "Bishop vs pawn", fen: "8/8/8/5p2/4B2k/8/6K1/8 b - - 0 1" },
  { group: "A typical position, by piece set", name: "Rook vs 2 pawns", fen: "8/6K1/8/3k4/3p4/8/2p1R3/8 b - - 0 1" },
];

export function emptyBoard() {
  return Array(64).fill(null);
}

/** Parse the placement and side-to-move of a FEN. Returns {board, stm} or throws. */
export function boardFromFen(fen) {
  const [placement, stm = "w"] = fen.trim().split(/\s+/);
  const rows = placement.split("/");
  if (rows.length !== 8) throw new Error("need 8 ranks");
  const board = emptyBoard();
  rows.forEach((row, i) => {
    const rank = 7 - i;
    let file = 0;
    for (const ch of row) {
      if (/[1-8]/.test(ch)) file += Number(ch);
      else if (/[pnbrqkPNBRQK]/.test(ch) && file < 8) board[rank * 8 + file++] = ch;
      else throw new Error("bad FEN");
    }
    if (file !== 8) throw new Error("rank must have 8 files");
  });
  return { board, stm: stm === "b" ? "b" : "w" };
}

/** FEN with no castling rights and no en passant (endgame positions). */
export function fenFromBoard(board, stm) {
  const rows = [];
  for (let rank = 7; rank >= 0; rank--) {
    let row = "";
    let empty = 0;
    for (let file = 0; file < 8; file++) {
      const p = board[rank * 8 + file];
      if (p) {
        if (empty) row += empty;
        empty = 0;
        row += p;
      } else empty++;
    }
    if (empty) row += empty;
    rows.push(row);
  }
  return `${rows.join("/")} ${stm} - - 0 1`;
}

/** Can `piece` stand on square `idx`? Pawns cannot be on the first or last rank. */
export function canPlace(piece, idx) {
  if (piece && piece.toLowerCase() === "p") {
    const rank = idx >> 3;
    return rank !== 0 && rank !== 7;
  }
  return true;
}

/** Put `piece` (or null) on `idx`. A second king of a colour replaces the first. */
export function place(board, idx, piece) {
  const next = board.slice();
  if (piece === "K" || piece === "k") {
    const old = next.indexOf(piece);
    if (old >= 0) next[old] = null;
  }
  next[idx] = piece;
  return next;
}

export function move(board, from, to) {
  if (from === to || !board[from]) return board;
  const piece = board[from];
  if (!canPlace(piece, to)) return board;
  const next = board.slice();
  next[from] = null;
  next[to] = piece;
  return next;
}

/** Plain-language problem with the position, or null if it can be classified. */
export function problem(board) {
  const count = (p) => board.filter((x) => x === p).length;
  if (count("K") !== 1 || count("k") !== 1) return "Place one white and one black king.";
  return null;
}

export function squareName(idx) {
  return "abcdefgh"[idx & 7] + ((idx >> 3) + 1);
}

const NAME = { Q: "queen", R: "rook", B: "bishop", N: "knight", P: "pawn" };

function side(s) {
  const pieces = [...s.slice(1)]; // drop the king
  if (!pieces.length) return "king";
  const counts = {};
  for (const c of pieces) counts[c] = (counts[c] || 0) + 1;
  const parts = ["Q", "R", "B", "N", "P"]
    .filter((c) => counts[c])
    .map((c) => (counts[c] > 1 ? `${counts[c]} ${NAME[c]}s` : `${counts[c] === 1 ? "" : ""}${NAME[c]}`));
  return parts.join(" + ");
}

/** "KRPvKR" -> "Rook + pawn vs rook" (a plain-words name of the endgame). */
export function describe(signature) {
  const [a, b] = signature.split("v");
  const text = `${side(a)} vs ${side(b)}`;
  return text.charAt(0).toUpperCase() + text.slice(1);
}
