# Publishing tpt-axiom to crates.io

Tracks which crates are published, in the order they must be published. A crate
can only be published after every crate it depends on (normal, build, or
optional) is already live on crates.io, because crates.io resolves dependencies
against the index.

## Publish order

| # | Crate | Version | Depends on (published) | Status |
|---|-------|---------|------------------------|--------|
| 1 | `tpt-axiom-core` | 0.1.0 | — | published |
| 2 | `tpt-axiom-ir` | 0.1.0 | — | published |
| 3 | `tpt-axiom-poseidon` | 0.1.0 | — | published |
| 4 | `tpt-axiom-macros` | 0.1.0 | — (dev-deps: ir, verify, zk) | published (without dev-deps, see wrinkles) |
| 5 | `tpt-axiom-verify` | 0.1.0 | ir | published |
| 6 | `tpt-axiom-zk` | 0.1.0 | ir (dev-dep: macros) | published |
| 7 | `tpt-axiom-interop` | 0.1.0 | core | published |
| 8 | `tpt-axiom-backend-arkworks` | 0.1.0 | ir, zk | published |
| 9 | `tpt-axiom-backend-halo2` | 0.1.0 | ir, zk (dev-dep: arkworks) | published |
| 10 | `tpt-axiom-cli` | 0.1.0 | ir, zk, arkworks, halo2 (optional) | published |
| 11 | `tpt-axiom` | 0.1.0 | core, ir, macros, zk, verify, interop, arkworks, halo2 (all optional except core/ir/macros/zk) | published |

Not published (`publish = false`): `tpt-axiom-backend-sp1`, `tpt-axiom-examples`,
`tpt-axiom-wasm`.

## Known wrinkles

- **Dev-dependency cycle.** `tpt-axiom-macros` dev-depends on `tpt-axiom-zk` and
  `tpt-axiom-verify`, and `tpt-axiom-zk` dev-depends on `tpt-axiom-macros`. Cargo
  resolves dev-dependencies when packaging, even with `--no-verify`, so `macros`
  cannot be published while those crates are missing from the index. For the first
  publish, `macros` was published with its three internal dev-dependencies
  (`ir`, `zk`, `verify`) removed from `crates/tpt-axiom-macros/Cargo.toml`, and
  they were restored afterwards. Consequence: the published `tpt-axiom-macros`
  0.1.0 manifest has no internal dev-dependencies, so its own test suite will not
  build from the crates.io source. Its consumers are not affected.
- **Category slug.** `compiler-plugins` is no longer accepted by crates.io. It was
  replaced with `compilers` in the workspace `Cargo.toml` and in
  `tpt-axiom-macros`. Crates already published before this change were not
  affected because they did not use the slug.
- **Rate limits.** crates.io limits how many *new* crates can be published in a
  short period (HTTP 429, with a retry time). Publishing stops for a while and
  then resumes; the remaining crates are published after the retry window.
- **Index propagation.** After each publish, wait until the crate shows up on the
  index before publishing a dependent crate (usually under a minute).
- **Versions are immutable.** A published version cannot be overwritten. Only
  `cargo yank` can hide it. Fix problems by bumping the workspace version.

## Commands

Dry run a crate (checks packaging and a build from the packaged source):

```
cargo publish -p <crate> --dry-run
```

Publish a crate:

```
cargo publish -p <crate>
```

For `tpt-axiom-macros` only (dev-dependency cycle, see above):

```
cargo publish -p tpt-axiom-macros --no-verify
```

## Checklist before starting

- [ ] Working tree clean and committed (`git status`)
- [ ] `cargo test --workspace` passes
- [ ] `cargo clippy --workspace` passes (CI gate)
- [ ] `cargo login` done (credentials in `~/.cargo/credentials.toml`)
- [ ] Each crate's `cargo publish --dry-run` passes for crates whose dependencies are already live

- **Umbrella README path.** `crates/tpt-axiom/src/lib.rs` included the root
  `README.md` via `../../../README.md`, which is not inside the packaged tarball,
  so verification failed. It now includes the crate's own `README.md`
  (`../README.md`), which the manifest already declares as the readme. The root
  README and the crate README differ, so doc tests now run against the crate README.

## Log

| Date (UTC) | Crate | Result |
|------------|-------|--------|
| 2026-12-25 | tpt-axiom-core, -ir, -poseidon | published |
| 2026-12-25 | tpt-axiom-macros | published (dev-deps stripped for this publish, see above) |
| 2026-12-25 | tpt-axiom-verify | published |
| 2026-12-25 | tpt-axiom-zk | published (after 429, retried after window) |
| 2026-12-25 | tpt-axiom-interop | published (after 429) |
| 2026-12-25 | tpt-axiom-backend-arkworks | published (after 429) |
| 2026-12-25 | tpt-axiom-backend-halo2 | published (after 429) |
| 2026-12-25 | tpt-axiom-cli | published (after 429) |
| 2026-12-25 | tpt-axiom | published (first attempt failed package verify: README include path, fixed; then 429, retried) |
