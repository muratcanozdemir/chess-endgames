# Stockfish.js (vendored)

The chess engine used for the optional computer opponent on the page.

* **What:** the *lite, single-threaded* WASM build of Stockfish.js 19 (a WebAssembly port of
  Stockfish by Nathan Rugg and Chess.com, based on Stockfish by T. Romstad, M. Costalba, J. Kiiski,
  G. Linscott and contributors). Source: <https://github.com/nmrugg/stockfish.js> and
  <https://github.com/official-stockfish/Stockfish>.
* **Version:** npm package `stockfish` 19.0.1, `package/bin/stockfish-19-lite-single.{js,wasm}`
  (tarball SHA-256 `c3695e2a3afbc61c6439c689cb8b95cec4627bcda407193f6b7c3a5702fac839`).
* **License:** GPL-3.0 (see `COPYING`), compatible with this project's GPL-3.0-or-later. The files
  are unmodified.
* **Why single-threaded:** the multi-threaded builds need cross-origin isolation headers, which
  GitHub Pages cannot send. The lite build is 1.8 MB; the full ones are about 94 MB.
* **Integrity:** `SHA256SUMS` lists the files as vendored; CI checks it (`sha256sum -c`).

To update, download the new tarball from the npm registry, extract only the two files and the
license, read the script, replace the files and regenerate `SHA256SUMS` and the version above.
