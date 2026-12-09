// Loader for endgames_wasm.wasm (no wasm-bindgen). Works in browsers and Node >= 18 (ES module).
export async function loadEngine(source) {
  const bytes = typeof source === "string" ? fetch(source) : source;
  const { instance } = typeof source === "string"
    ? await WebAssembly.instantiateStreaming(bytes, {})
    : await WebAssembly.instantiate(source, {});
  const x = instance.exports;
  const enc = new TextEncoder();
  const dec = new TextDecoder();
  return {
    /** @returns {{ok:boolean, signature?:string, features?:number[], key?:string, version?:string, error?:string}} */
    analyze(fen) {
      const b = enc.encode(fen);
      const p = x.alloc(b.length);
      new Uint8Array(x.memory.buffer, p, b.length).set(b);
      x.analyze(p, b.length);
      x.dealloc(p, b.length);
      const out = new Uint8Array(x.memory.buffer, x.result_ptr(), x.result_len());
      return JSON.parse(dec.decode(out));
    },
    /**
     * The rules for a position: `{ok, fen, check, status, moves:[{from,to,promo,san,fen}]}`.
     * `status` is ongoing, checkmate, stalemate, insufficient or fifty. Each move carries the
     * position after it, so playing a move is just taking its `fen`.
     */
    legal(fen) {
      const b = enc.encode(fen);
      const p = x.alloc(b.length);
      new Uint8Array(x.memory.buffer, p, b.length).set(b);
      x.legal(p, b.length);
      x.dealloc(p, b.length);
      const out = new Uint8Array(x.memory.buffer, x.result_ptr(), x.result_len());
      return JSON.parse(dec.decode(out));
    },
  };
}
