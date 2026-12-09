# CI/CD and deployment

| Workflow | Trigger | What it does |
|---|---|---|
| `ci.yml` | push, pull request | `cargo fmt --check`, `clippy -D warnings`, tests, WASM build and Node smoke test |
| `pages.yml` | push to `main`, pull request, monthly, manual | builds WASM, rustdoc, this book **and the dataset** (latest 24 broadcast months, up to 5 pieces); deploys to GitHub Pages (pull requests build but never deploy; see below for what is reused) |
| `release-please.yml` | push to `main` | opens/updates a release PR from Conventional Commits; on merge tags the release, publishes `endgames-core` and `endgames-pipeline` to crates.io, attaches the pipeline binary |

The deployed site has three parts:

```text
/            the web app (index.html, js/, endgames_wasm.wasm)
/data/       the dataset built in the workflow (manifest.json, shards/)
/book/       this book
/api/        rustdoc for all crates
```

## What the Pages workflow reuses

Building the site is slow mostly because of the dataset (24 months of games, replayed against the
tablebase). Two things are reused, both as workflow artifacts, which any run of the repository can
read (a cache written by a pull request cannot be read from `main`):

* **The dataset is kept for a week.** Its key is the number of months, a hash of the code that
  builds it (`core/src`, `pipeline/src`, their manifests and `Cargo.lock`), a hash of the list of
  the newest broadcast months, and the ISO week. A push that touches only the page, the docs or
  the tests therefore skips the tablebase download and the pipeline; a change to the pipeline or
  core code, a new month from Lichess, or a new week rebuilds it.
* **A finished site is deployed, not rebuilt.** Every build uploads `_site` as an artifact named
  after the hash of the source tree (plus the dataset window). A run on `main` whose tree is
  identical to one a pull request already built, which is the usual case right after a merge,
  finds that artifact and deploys it: nothing is built, tested or downloaded. If `main` has moved
  since the pull request was built, the trees differ and the site is built again.

Only artifacts made by runs of this repository are used, never a fork's. Pull requests always
build in full, since that is their test. To ignore all of this, run the workflow by hand with
*rebuild* ticked.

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
