# tpt-axiom-zk

Backend-agnostic zero-knowledge abstractions for
[`tpt-axiom`](https://github.com/tpt-solutions/tpt-axiom) — `no_std`.

Two traits sit at the seam between the Rust source and any concrete proving
system:

- [`CircuitDefinition`] — implemented by the `#[zk_provable]` macro (from
  `tpt-axiom-macros`) for every annotated function. Its `build` method lowers
  the function's constraints into a `tpt_axiom_ir::ConstraintSystem`.
- [`ZkBackend`] — the trait adapter crates (`tpt-axiom-backend-halo2`,
  `tpt-axiom-backend-arkworks`, `tpt-axiom-backend-sp1`) implement to compile
  an IR circuit, generate keys, prove, and verify.

```rust,ignore
fn compile_and_prove<B: ZkBackend>(backend: &B, circuit: &impl CircuitDefinition) {
    let ir = circuit.build();
    let compiled = backend.compile(&ir).unwrap();
    let (pk, vk) = backend.generate_keys(&ir, &[]).unwrap();
    // ...
}
```

## Modules

- `driver` — the checked prove path: `keygen`, `prove_named`, `prove_ir_named`
  and `verify_claim`. Every prover goes through IR validation, witness
  resolution and the constraint check before any proving work.
- `named` — `NamedWitness`, name-keyed witness values. A map is checked to be
  complete before it resolves onto the positional form, so a half-filled or
  out-of-order witness cannot restate the claim. Values above `i64::MAX` are a
  named error. With the `serde` feature it has a wire format.
- `layout` — `InputLayout`, the public-input layout printout: every slot's name,
  visibility, declared type and output marker.
- `options` — `KeygenOptions`, typed key-generation parameters with validated
  ranges, exposed through `ZkBackend::generate_keys_with_options`.
- `claim` — `ProofClaim<B>`, a data-only verification boundary, and
  `ProofEnvelope`, the version-tagged wire format that carries a claim as JSON
  and keeps its IR-digest binding.
- `witness` — backend-agnostic IR-level witness validation, which rejects a
  false witness at prove time with the index of the violated constraint. It also
  solves free (auxiliary) witness variables by exhaustive search, up to 16 of them.
- `registry` (feature `registry`) — a link-time circuit registry, backed by
  `linkme`. Functions marked `#[zk_provable(…, register)]` can be enumerated by a
  binary, which is how `cargo axiom check` finds them.
- `conformance` (feature `conformance`) — the shared example circuits and the
  happy-path and rejection-path assertions that every backend's test suite runs.

## Status

Two proving backends implement `ZkBackend`: `tpt-axiom-backend-halo2` (IPA over
Vesta) and `tpt-axiom-backend-arkworks` (Groth16 over BLS12-381). Both produce and
verify real proofs. `tpt-axiom-backend-sp1` implements the contract but reports
`Unavailable` for proving until the SP1 toolchain lowering exists.

## License

Dual-licensed under [MIT](../../LICENSE-MIT) or [Apache-2.0](../../LICENSE-APACHE), at your option.
