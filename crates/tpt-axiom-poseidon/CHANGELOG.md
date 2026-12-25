# Changelog

All notable changes to `tpt-axiom-poseidon` are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this crate adheres to [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- `Poseidon<F>`: the permutation over any `ff::PrimeField`, at width 3 with
  `R_F = 8` and `R_P = 57` (`Poseidon::width3()`), and `hash2(l, r)` for
  two-to-one compression.
- Parameter generation from the Grain-SR LFSR. The MDS matrix draws its
  elements by reduction modulo `p`, and the round constants by rejection, as
  the reference procedure does.
- Interoperability check: `poseidon(1, 2)` over BN254 matches circomlib's test
  vector (`tests/vectors.rs`).
- `MerkleTree<F>` and `MerkleProof<F>`: a binary Poseidon tree with membership
  verification. Leaves past the real ones are zero padding.
- `halo2` feature: a membership circuit that proves a secret leaf lies under a
  public root, with `keygen`, `prove` and `verify`. Tests cover the honest
  round trip and rejections for a forged leaf, a wrong direction bit and a wrong
  root.

### Not yet

- Membership is not exposed through the `tpt-axiom` IR. The IR's public inputs
  are `i64` scalars, so a field-typed public input is needed first.
- The crate is not published to crates.io.
