// Small static boards for thumbnails. Pure string builder (no DOM access).
import { boardFromFen, pieceSrc } from "./board.js";

const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));

/** HTML for an 8x8 thumbnail of the position in `fen`; White at the bottom. */
export function miniBoardHtml(fen) {
  let board;
  try {
    ({ board } = boardFromFen(fen));
  } catch {
    return '<div class="mini mini-bad" aria-hidden="true"></div>';
  }
  let cells = "";
  for (let rank = 7; rank >= 0; rank--) {
    for (let file = 0; file < 8; file++) {
      const p = board[rank * 8 + file];
      const shade = (rank + file) % 2 ? "l" : "d";
      cells += `<i class="${shade}">${p ? `<img src="${esc(pieceSrc(p))}" alt="">` : ""}</i>`;
    }
  }
  return `<div class="mini" role="img" aria-label="${esc(fen.split(" ")[0])}">${cells}</div>`;
}
