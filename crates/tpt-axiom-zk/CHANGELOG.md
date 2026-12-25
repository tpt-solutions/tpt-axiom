# Changelog

All notable changes to `tpt-axiom-zk` are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this crate adheres to [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- `ProofEnvelope` — a version-tagged (wire v1), `serde`-optional portable form of
  a claim: backend name, circuit name, the `ir_digest` binding, the public inputs
  and the canonical proof bytes. `ProofClaim::to_envelope`/`from_envelope`
  round-trip a claim through JSON with its digest binding intact, so a shipped
  proof still verifies against its own circuit and still refuses a different
  one; a foreign backend name or wire version decodes to `None`.
- `ZkBackend::encode_proof`/`decode_proof` hooks (defaulting to `None`) letting a
  backend opt into envelope serialization.
- `ProofClaim` gains `PartialEq`/`Eq` where the backend's proof type supports it.
- `claim` module: `ProofClaim<B: ZkBackend>` — the portable, data-only
  verification boundary between probabilistic computation and zero-knowledge
  proof (circuit name + public inputs + opaque proof, verified through any
  backend without leaking backend types upstream).
- `witness` module: backend-agnostic IR-level witness validation
  (`WitnessError::Arity` / `Violated`, `check`, `evaluate_nodes`) used by
  every backend to reject false witnesses at prove time.
- `conformance` feature exposing `conformance` drivers: the shared example
  circuits (`prove_balance_transfer`, `weighted_sum`, `bounds_check` with
  signed witnesses) and generic happy/rejection-path assertions every
  backend's test suite runs.
- `driver` module: `keygen`, `prove_named`, `prove_ir_named` and `verify_claim`,
  one checked path from a typed input to a verified proof.
- `named` module: `NamedWitness` and `NamedWitnessError`, name-keyed witness
  assignment that resolves onto the positional form only after the map is
  checked complete. With the `serde` feature it has a wire format.
- `layout` module: `InputLayout` and `InputSlot`, the public-input layout
  printout.
- `options` module: `KeygenOptions` with validated ranges (`range_bits` in
  `1..=64`, optional `k`), exposed through
  `ZkBackend::generate_keys_with_options`. The existing key encoding is unchanged.
- `registry` module (feature `registry`): a `linkme`-backed link-time circuit
  registry, with `registered`, `sorted`, `find` and `describe`. Entries store a
  builder, so a registry entry cannot describe a different circuit from the one
  the code builds. `linkme` is re-exported, so registered circuits need no extra
  dependency.
- Free (auxiliary) witness variables: `witness::solve_free_variables` solves
  them by exhaustive search over their domain, capped at 16 variables. Free
  variables ride the secret slice's tail, and `NamedWitness` refuses them as
  inputs.

### Changed

- Crate renamed from `axiom-zk` to `tpt-axiom-zk`.

## [0.1.0] - Phase 2

### Added

- `CircuitDefinition` trait, implemented by `#[zk_provable]`-generated code.
- `ZkBackend` trait, the contract backend adapter crates implement.
