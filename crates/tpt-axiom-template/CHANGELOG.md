# Changelog

All notable changes to `tpt-axiom-template` are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this template adheres to [Semantic Versioning](https://semver.org/) for the
generated project's shape.

This crate is a `cargo generate` template, not a published package. Its
metadata lives in the generated project's `Cargo.toml.liquid`.

## [Unreleased]

### Added

- `TEMPLATE-README.md`: usage, the generated project's contents, and the
  `cargo generate` invocation.
- The generated project depends on the `tpt-axiom` umbrella crate with the
  `halo2` feature, and on `tpt-axiom-backend-halo2` as a dev dependency.
- `src/main.rs` starter: a `Fuzzy` sensor-fusion computation, and the
  `prove_age_over` circuit proven and verified through the halo2 backend.
- A `cargo test` round trip for the circuit, including rejection of an
  underage witness.

### Changed

- Template is outside the workspace. It depends on the published `tpt-axiom`
  crates rather than path dependencies, so it stays usable as a starter.
