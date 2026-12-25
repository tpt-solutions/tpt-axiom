# Changelog

All notable changes to `tpt-axiom-cli` are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this crate adheres to [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- The real `cargo axiom` command surface, with `--json` on every command:
  - `doctor`: version, compiled-in backends and registered circuits.
  - `inspect [CIRCUIT]` and `check [CIRCUIT]`: describe circuits, and validate
    every registered circuit as a build-time gate. `check` walks the link-time
    circuit registry.
  - `explain CIRCUIT`: a text or JSON account of each constraint.
  - `keygen`, `prove --input --out`, and `verify --proof`: a real halo2 round
    trip through name-keyed JSON inputs and a `ProofEnvelope`. Inputs are checked
    before proving. Verification checks the envelope's committed IR digest.
  - `new PATH [--template DIR] [--tpt-axiom-path PATH]`: scaffolds the built-in
    starter or a local template, filling in `{{project-name}}` and dropping a
    trailing `.liquid`. Refuses a non-empty directory.
  - `bench CIRCUIT --input --iterations N`: min, median and max for compile,
    keygen, prove and verify. Rejects a run whose honest proof fails to verify.
  - `completions SHELL`: bash, zsh, fish, PowerShell and elvish, via
    `clap_complete`.
- A library/binary split (`tpt_axiom_cli::run_command`), so the surface is
  unit-tested in-process.
- Exit codes that separate a clean negative (proof did not verify → `1`) from a
  tool error (→ `2`).

### Changed

- Crate renamed from `axiom-cli` to `tpt-axiom-cli`.
- The binary is `cargo-axiom` (run as `cargo axiom`). The Phase 0 name `axiom`
  is no longer produced.
- Proving backends are feature-gated (`halo2`, `arkworks`, `full`), so a
  verifier-only install does not pull in a prover stack.

## [0.1.0] - Phase 0

### Added

- `axiom` binary with `help`/`version`/`keys`/`verify` command surface.
  `keys` and `verify` were stubs pending Phase 3/4 work.
