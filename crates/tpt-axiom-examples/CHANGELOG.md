# Changelog

All notable changes to `tpt-axiom-examples` are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this crate adheres to [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Consolidated example crate. Every worked example now lives here, so one crate
  depends on the umbrella crate, both real backends, the serde and conformance
  features, and `serde_json`. CI and the documentation refer to
  `cargo run -p tpt-axiom-examples --example <name>`.
- `square_estimate_claim`: a verifiable nonlinear claim. It publishes the
  second-order delta-method transform `(m², 4m²v)` of a secret estimate and
  proves it clears a threshold. Forged mean, forged variance, a swapped secret
  and a negative variance are rejected. Runs in CI.
- `sensor_fusion_claim`: a verifiable minimum-variance fusion of two secret
  readings, cross-checked against `Fuzzy::fuse`, with three forgeries rejected.
- `credit_score_gate`: a private score gate over a public scorecard, with a
  near-miss and a tampered threshold rejected.
- `onchain_export`: generates a Solidity Groth16 verifier that uses the EIP-2537
  BLS12-381 precompiles, plus a Foundry test that embeds a real proof. The
  companion test `onchain_pairing_check` checks the exact pairing input the
  contract sends.
- `proof_service`: separate prover and verifier roles over localhost TCP,
  exchanging only a serialized `ProofEnvelope`.
- `custom_backend`: a complete `ZkBackend` skeleton with no cryptography, for
  adapter authors.
- `ab_test`, `ml_decision_abstention`, `age_proof`, `sensor_fusion`, `monte_carlo`,
  `kalman_filter`, `backend_comparison`, `balance_transfer_prove` and
  `balance_transfer_verify`.

### Fixed

- The `balance_transfer_prove` and `balance_transfer_verify` headers gave the
  old `tpt-axiom-backend-halo2` example path. They now give
  `tpt-axiom-examples`.
