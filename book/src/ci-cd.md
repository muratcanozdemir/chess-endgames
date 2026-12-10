# CI/CD and deployment

| Workflow | Trigger | What it does |
|---|---|---|
| `ci.yml` | push, pull request | `cargo fmt --check`, `clippy -D warnings`, tests, WASM build and Node smoke test |
| `pages.yml` | push to `main`, pull request, manual | builds WASM, rustdoc, this book, adds the dataset pinned in `DATASET`; deploys to GitHub Pages (pull requests build but never deploy; see below for what is reused) |
| `dataset-check.yml` | weekly, manual | opens an issue when Lichess has a broadcast month newer than the one in `DATASET` |
| `release-please.yml` | push to `main` | opens/updates a release PR from Conventional Commits; on merge tags the release, publishes `endgames-core` and `endgames-pipeline` to crates.io, attaches the pipeline binary |

The deployed site has three parts:

```text
/            the web app (index.html, js/, endgames_wasm.wasm)
/data/       the downloaded dataset (manifest.json, shards/)
/book/       this book
/api/        rustdoc for all crates
```

## Where the dataset comes from

CI does not build it: the 6-piece tables (68 GiB) do not fit on a hosted runner. `DATASET` holds
a release tag and a SHA-256; the workflow downloads that release's `dataset.tar.gz`, verifies it,
and runs `tests/presets_check.mjs` on it, which fails if the data's `FEATURE_VERSION` differs
from the WASM module's. See [Building a dataset](guide-dataset.md).

## What the Pages workflow reuses

Every build uploads `_site` as an artifact named after the hash of the source tree, which
includes `DATASET`. A run on `main` whose tree is identical to one a pull request already built,
which is the usual case right after a merge, finds that artifact and deploys it: nothing is
built, tested or downloaded. If `main` has moved since the pull request was built, the trees
differ and the site is built again. Only artifacts made by runs of this repository are used,
never a fork's. Pull requests always build in full, since that is their test. To ignore this,
run the workflow by hand with *rebuild* ticked.

Enable Pages once under *Settings → Pages → Source: GitHub Actions*. The deploy job needs
`pages: write` and `id-token: write`. The deployed output must stay below 1 GB, a deployment
must finish within 10 minutes, and the soft bandwidth limit is 100 GB per month.

## Releases

Commit messages follow [Conventional Commits](https://www.conventionalcommits.org/)
(`feat:`, `fix:`, `feat!:`). release-please keeps a release PR open with version bumps and
changelogs for the three crates (`endgames-wasm` is `publish = false`). Merging it creates the
tags and GitHub release.

Publishing uses crates.io [trusted publishing](https://crates.io/docs/trusted-publishing): the
publish job trades GitHub's OIDC token for a short-lived crates.io token, so no API token is
stored. It needs, once:

1. on crates.io, for each published crate (`endgames-core`, `endgames-pipeline`), under
   *Settings → Trusted Publishing*, a GitHub publisher with owner `muratcanozdemir`, repository
   `chess-endgames`, workflow `release-please.yml` and environment `crates-io`;
2. a `crates-io` environment (*Settings → Environments*), ideally with required reviewers,
   because a published version can be yanked but never deleted;
3. *Settings → Actions → General → Allow GitHub Actions to create and approve pull requests*.

The first release (0.1.0) was pinned with `release-as`; that pin is removed, so later versions
follow the Conventional Commits since the last release (while below 1.0, a breaking change or a
feature bumps the minor version and a fix the patch version).
