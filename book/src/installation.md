# Installation

You need:

* Rust **1.97 or newer** (`shakmaty` requires it). Check with `rustc --version`.
* The WASM target: `rustup target add wasm32-unknown-unknown`.
* Node.js 18+ (only for the WASM smoke test).
* For dataset building: Syzygy **WDL** tables for 3–6 pieces (about 68 GiB) from
  <https://tablebase.lichess.ovh/tables/standard/> (`3-4-5-wdl/` and `6-wdl/`).

```console
git clone git@github.com:muratcanozdemir/chess-endgames.git
cd chess-endgames
cargo build --workspace
```

## Dependencies and licences

`endgames-pipeline` uses `shakmaty` and `shakmaty-syzygy` (GPL-3.0-or-later). See
[Licensing](licensing.md).
