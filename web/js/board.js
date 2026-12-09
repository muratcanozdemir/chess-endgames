// Pure board logic (no DOM). Board = array of 64 entries, index = rank * 8 + file, a1 = 0.
// Each entry is a FEN piece letter ("P", "n", ...) or null.

// Solid glyphs for both colours; CSS colours them white or black. U+FE0E forces text (not emoji) style.
const SOLID = { K: "\u265A", Q: "\u265B", R: "\u265C", B: "\u265D", N: "\u265E", P: "\u265F\uFE0E" };
export const GLYPH = Object.fromEntries(
  Object.entries(SOLID).flatMap(([k, g]) => [[k, g], [k.toLowerCase(), g]])
);

export const PRESETS = [
  { name: "Lucena (rook + pawn)", fen: "1K1k4/1P6/8/8/8/8/r7/2R5 w - - 0 1" },
  { name: "Philidor defence", fen: "4k3/R7/3r4/3P4/4K3/8/8/8 w - - 0 1" },
  { name: "Opposition (king + pawn)", fen: "8/8/8/4k3/8/4K3/4P3/8 w - - 0 1" },
  { name: "Rook pawn + wrong bishop", fen: "7k/8/8/8/8/8/P7/K1B5 w - - 0 1" },
  { name: "Bishop + knight mate", fen: "8/8/8/4k3/8/2K5/8/5BN1 w - - 0 1" },
  { name: "Rook vs pawn", fen: "8/5k2/8/8/3K4/8/4p3/7R w - - 0 1" },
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
