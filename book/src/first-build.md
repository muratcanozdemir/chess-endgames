# First build

```console
cargo test --workspace
cargo build -p endgames-wasm --profile wasm --target wasm32-unknown-unknown
node tests/wasm_smoke.mjs
```

Serve the site locally (copy the module next to `index.html` first):

```console
mkdir -p _site && cp -r web/* _site/
cp target/wasm32-unknown-unknown/wasm/endgames_wasm.wasm _site/
python3 -m http.server -d _site 8000
```

Open <http://localhost:8000>, paste a FEN, and press *Classify*. Without a dataset the page
shows the canonical class only.
