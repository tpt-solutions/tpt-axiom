# tpt-axiom-examples

The worked examples for the whole `tpt-axiom` ecosystem, collected in one crate.
Each example documents its expected output in its header comment. Every example
runs in CI, so the documented behaviour cannot drift without a failing build.

This crate is `publish = false`. It exists so the examples can depend on every
backend, the umbrella crate, and the serde and conformance features at once,
without forcing those dependencies onto any library.

The index of examples, with the reasoning behind each one, lives in the
repository's [examples README](../../examples/README.md).

## Running an example

```sh
cargo run -p tpt-axiom-examples --example kalman_filter
cargo run -p tpt-axiom-examples --example backend_comparison
```

Examples that write or read files take a directory argument:

```sh
cargo run -p tpt-axiom-examples --example balance_transfer_prove -- target/demo-proof
cargo run -p tpt-axiom-examples --example balance_transfer_verify -- target/demo-proof
```

## The examples

### Probabilistic arithmetic

| Example | What it shows |
| --- | --- |
| `kalman_filter` | A 1-D Kalman filter built only from `+` and `*` on `Fuzzy<f64>`. Uncertainty propagates automatically. |
| `monte_carlo` | 500 000 simulated draws, checked against the analytic propagation that `Fuzzy` applies. |
| `sensor_fusion` | Three noisy range sensors fused by minimum variance. The fused estimate is sharper than any single sensor. |
| `ab_test` | An A/B test decided with conjugate `Beta` posteriors, credible intervals, and `P(B > A)` by quadrature against an explicit ship bar. |
| `ml_decision_abstention` | A classifier's logits become a distribution, and a policy commits, reviews or abstains. Abstention is a first-class outcome. |

### Zero-knowledge circuits

| Example | What it shows |
| --- | --- |
| `age_proof` | Prove you are 18 or over without revealing your age or birth year. Includes an underage witness that the prover must refuse. |
| `sensor_fusion_claim` | Publish a fused estimate and prove it is the minimum-variance combination of two secret readings, and that it clears a threshold. Three forgeries are rejected. |
| `square_estimate_claim` | Publish the second-order delta-method transform `y = x²` of a secret estimate, with its mean and variance, and prove it. Forged mean, variance and a negative variance are rejected. |
| `credit_score_gate` | Prove a private applicant's score clears a lending threshold, from a public scorecard, without revealing the score. Near-miss and tampered-threshold forgeries are rejected. |
| `balance_transfer_prove` | The milestone circuit proven with real halo2 proofs. Writes the proof and public inputs to a directory. |
| `balance_transfer_verify` | Verifies that proof in a separate process. This binary contains no proving code. |
| `backend_comparison` | The same circuit through halo2 and arkworks, side by side. A quick timing view; use `cargo bench` for rigorous numbers. |
| `custom_backend` | A complete `ZkBackend` implementation with no cryptography, for adapter authors. Its "proof" is the witness itself. |

### Services and on-chain verification

| Example | What it shows |
| --- | --- |
| `proof_service` | Separate prover and verifier roles over localhost TCP. Only a serialized `ProofEnvelope` crosses the wire, and a tampered envelope is refused. |
| `onchain_export` | Proves `prove_balance_transfer` with arkworks Groth16 and generates a Solidity verifier that uses the EIP-2537 BLS12-381 precompiles, with a Foundry test containing the same proof. |

## Tests

`tests/onchain_pairing_check.rs` checks the pairing input that the generated
Solidity contract sends to the precompiles. It decodes that input back into arkworks
points and asserts the Groth16 pairing equation holds. It catches a mismatch
between the contract and arkworks before the contract is ever deployed.

```sh
cargo test -p tpt-axiom-examples
```

## Adding an example

1. Put the file in `examples/`, and open it with a header comment that states the
   scenario and the expected output.
2. Make the output deterministic, or check it in the header.
3. Add a `cargo run` line to the example job in `.github/workflows/ci.yml`.
4. Add an entry to the root [examples README](../../examples/README.md).

## License

Dual-licensed under [MIT](../../LICENSE-MIT) or [Apache-2.0](../../LICENSE-APACHE), at your option.
