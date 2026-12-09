# WASM interface

`endgames-wasm` exports plain C functions; there is no `wasm-bindgen`.

| Export | Description |
|---|---|
| `alloc(n) -> ptr` | allocate `n` bytes in linear memory |
| `dealloc(ptr, n)` | free a buffer from `alloc` |
| `analyze(ptr, n) -> i32` | analyse the FEN at `ptr`; `0` ok, `1` error |
| `legal(ptr, n) -> i32` | the rules for the FEN at `ptr`: legal moves and game status; `0` ok, `1` error |
| `result_ptr()`, `result_len()` | location of the UTF-8 JSON result |

Result on success:
`{"ok":true,"signature":"KPvK","features":[…],"key":"<hex>","version":"<hex>"}`;
on error: `{"ok":false,"error":"…"}`.

`legal` returns `{"ok":true,"fen":…,"check":false,"status":"ongoing","moves":[{"from":12,"to":28,"promo":0,"san":"e4","fen":"…"}]}`.
Squares are `rank * 8 + file` with a1 = 0; `status` is `ongoing`, `checkmate`, `stalemate`, `insufficient` or
`fifty`; each move carries the FEN of the position after it, so playing a move is taking its `fen`. The
FEN may carry the en passant square, the half-move clock and the move number.

`web/js/engine.js` wraps this in `loadEngine(url).analyze(fen)` and `.legal(fen)`. The Rust function
`analyze_json` behind it is unit-tested natively and by `tests/wasm_smoke.mjs`.
