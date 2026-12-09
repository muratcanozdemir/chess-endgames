# WASM interface

`endgames-wasm` exports plain C functions; there is no `wasm-bindgen`.

| Export | Description |
|---|---|
| `alloc(n) -> ptr` | allocate `n` bytes in linear memory |
| `dealloc(ptr, n)` | free a buffer from `alloc` |
| `analyze(ptr, n) -> i32` | analyse the FEN at `ptr`; `0` ok, `1` error |
| `result_ptr()`, `result_len()` | location of the UTF-8 JSON result |

Result on success:
`{"ok":true,"signature":"KPvK","features":[…],"key":"<hex>","version":"<hex>"}`;
on error: `{"ok":false,"error":"…"}`.

`web/js/engine.js` wraps this in `loadEngine(url).analyze(fen)`. The Rust function
`analyze_json` behind it is unit-tested natively and by `tests/wasm_smoke.mjs`.
