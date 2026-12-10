# Development notes

```console
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Changing a feature's meaning requires editing `SPEC` in `core/src/features.rs`, which changes
`FEATURE_VERSION`; update the pinned value in the test and regenerate datasets.

Do not add the `regex` crate or enable dev features of `btoi`; the supply-chain waiver for
`btoi` depends on that path being unused.
