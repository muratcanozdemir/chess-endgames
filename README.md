# chess-endgames

Classify strong players' endgames into position classes and compare real results with
Syzygy tablebase results. Rust core → WASM → static GitHub Pages site.

**Status (2026-12-10): no-go.** The position classes say very little beyond the piece set and the
tablebase result (see `docs/CHARTER.md`). Development has stopped; the site stays online and its
dataset is still rebuilt.

* **Site:** https://muratcanozdemir.github.io/chess-endgames/
* **Book:** https://muratcanozdemir.github.io/chess-endgames/book/
* **API docs:** https://muratcanozdemir.github.io/chess-endgames/api/endgames_core/

```console
cargo test --workspace
cargo build -p endgames-wasm --profile wasm --target wasm32-unknown-unknown && node tests/wasm_smoke.mjs
```

The dataset (latest 24 Lichess broadcast months, both players rated 2000 or higher, positions up
to 6 pieces) is built with `scripts/build-dataset.sh <tables> --publish`, uploaded as a release
asset and pinned in `DATASET`. Nothing generated is committed.

Code: GPL-3.0-or-later (`LICENSE`). Data: CC BY-SA 4.0 (`DATA_LICENSE`), derived from
Lichess broadcasts. Piece graphics (`web/pieces`): cburnett set by Colin M.L. Burnett,
GPL-2.0-or-later (see `web/pieces/LICENSE.md`). See `docs/CHARTER.md` and the book for design and usage.
