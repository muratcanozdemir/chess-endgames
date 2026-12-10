# Introduction

**This project is closed (2026-12-10).** Its go/no-go test came out no-go: the position classes
say very little beyond the piece set and the tablebase result. The site stays online with its
last dataset.

Strong players do not search endgames from scratch; they steer into a small set of known
structures (Lucena, Philidor, key squares, opposition) and know the technique. This project
models that skill as **classification**: it groups real endgame positions into *classes* that
are equivalent for practical purposes, and compares what strong players actually scored in
each class with what the Syzygy tablebase says is theoretically correct.

The output is a static website: a Rust library compiled to WebAssembly reduces any position to
its class in the browser, and precomputed data says how humans fared there.

The workspace has three crates:

| Crate | Purpose |
|---|---|
| `endgames-core` | Canonical form and features. No dependencies; shared by pipeline and browser. |
| `endgames-pipeline` | Offline CLI: PGN → first ≤6-piece position → Syzygy WDL → classes → JSON shards. |
| `endgames-wasm` | The WASM build of the core, with a tiny `extern "C"` interface. |

The central design rule: **one code path**. The offline pipeline and the browser call the same
reduction function, so keys match exactly. Every dataset records the hash of the feature
specification, and the page refuses data produced by a different one.
