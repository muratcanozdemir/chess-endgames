# CI/CD and deployment

| Workflow | Trigger | What it does |
|---|---|---|
| `ci.yml` | push, pull request | `cargo fmt --check`, `clippy -D warnings`, tests, WASM build and Node smoke test |
| `pages.yml` | push to `main` | builds WASM, rustdoc and this book; assembles one site and deploys to GitHub Pages |
| `release.yml` | tag `v*` | builds the pipeline binary and attaches it to a GitHub release |

The deployed site has three parts:

```text
/            the web app (index.html, js/, endgames_wasm.wasm, data/)
/book/       this book
/api/        rustdoc for all crates
```

Enable Pages once under *Settings → Pages → Source: GitHub Actions*. The deploy job needs
`pages: write` and `id-token: write`. The deployed output must stay below 1 GB, a deployment
must finish within 10 minutes, and the soft bandwidth limit is 100 GB per month.
