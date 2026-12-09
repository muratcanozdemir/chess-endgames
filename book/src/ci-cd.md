# CI/CD and deployment

| Workflow | Trigger | What it does |
|---|---|---|
| `ci.yml` | push, pull request | `cargo fmt --check`, `clippy -D warnings`, tests, WASM build and Node smoke test |
| `pages.yml` | push to `main`, pull request, monthly, manual | builds WASM, rustdoc, this book **and the dataset** (latest 24 broadcast months, up to 5 pieces); deploys to GitHub Pages (pull requests build but never deploy) |
| `release-please.yml` | push to `main` | opens/updates a release PR from Conventional Commits; on merge tags the release, publishes `endgames-core` and `endgames-pipeline` to crates.io, attaches the pipeline binary |

The deployed site has three parts:

```text
/            the web app (index.html, js/, endgames_wasm.wasm)
/data/       the dataset built in the workflow (manifest.json, shards/)
/book/       this book
/api/        rustdoc for all crates
```

Enable Pages once under *Settings → Pages → Source: GitHub Actions*. The deploy job needs
`pages: write` and `id-token: write`. The deployed output must stay below 1 GB, a deployment
must finish within 10 minutes, and the soft bandwidth limit is 100 GB per month.

## Releases

Commit messages follow [Conventional Commits](https://www.conventionalcommits.org/)
(`feat:`, `fix:`, `feat!:`). release-please keeps a release PR open with version bumps and
changelogs for the three crates (`endgames-wasm` is `publish = false`). Merging it creates the
tags and GitHub release.

Publishing needs, once:

1. a crates.io API token with the `publish-new` and `publish-update` scopes, stored as the
   repository secret `CARGO_REGISTRY_TOKEN`;
2. a `crates-io` environment (*Settings → Environments*), ideally with required reviewers,
   because a published version can be yanked but never deleted;
3. *Settings → Actions → General → Allow GitHub Actions to create and approve pull requests*.

The first release is pinned to `0.1.0` with `release-as`; remove those lines from
`release-please-config.json` after it ships.
