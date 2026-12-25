# tpt-axiom-backend-arkworks

The [arkworks](https://arkworks.rs) adapter for
[`tpt-axiom`](https://github.com/tpt-solutions/tpt-axiom). It implements
`tpt_axiom_zk::ZkBackend` with Groth16 over the BLS12-381 pairing-friendly curve.
A circuit written as an ordinary Rust function with `#[zk_provable]` can be
compiled, set up, proved and verified with real Groth16 proofs.

## At a glance

| Property | Value |
| --- | --- |
| Proof system | Groth16 (R1CS arithmetization) |
| Curve | BLS12-381 |
| Trusted setup | **Per-circuit.** `generate_keys` runs a circuit-specific setup, which needs an honest ceremony for production use |
| Verifying key | Serializable (`to_bytes` / `from_bytes`) and shippable |
| Proof size | Compact: a Groth16 proof is three group elements |
| Integer model | `i64` scalars, with declared width and signedness enforced by range checks |
| Features | None. This crate has no optional features |

Choose this backend when proof and verifying-key size matter more than avoiding
a trusted setup, or when you need the Solidity verifier path (see
`tpt-axiom-examples`' `onchain_export`). For a transparent setup and faster
proving, see [`tpt-axiom-backend-halo2`](../tpt-axiom-backend-halo2/README.md).

## Quick start

Through the umbrella crate:

```toml
[dependencies]
tpt-axiom = { version = "0.1", features = ["arkworks"] }
```

```rust,ignore
use tpt_axiom::prelude::*;

#[zk_provable(backend = "arkworks")]
fn prove_balance_transfer(
    #[public] sender_balance: u64,
    #[public] receiver_balance: u64,
    #[secret] amount: u64,
) {
    assert!(sender_balance >= amount);
    let new_receiver_balance = receiver_balance + amount;
    assert_eq!(new_receiver_balance, receiver_balance + amount);
}

let backend = ArkworksBackend;
let ir = ProveBalanceTransfer.build();
let circuit = backend.compile(&ir)?;
let (pk, vk) = backend.generate_keys(&ir, &[])?;
let proof = backend.prove(&circuit, &pk, &[50, 20], &[30])?;
assert!(backend.verify(&vk, &[50, 20], &proof)?);
```

The `ZkBackend` calls are `compile`, `generate_keys`, `prove` and `verify`. Keys
and proofs can be serialized, so the prover and verifier can run in different
processes:

```rust,ignore
use tpt_axiom_backend_arkworks::to_bytes;

let vk_bytes = to_bytes(&vk)?;      // ship these to the verifier
let proof_bytes = to_bytes(&proof)?;
```

The verifier process rebuilds each value with `from_bytes::<T>` for the type
`T` it expects. Trailing bytes are an error, so a truncated or concatenated
file cannot pass as a valid key.

## How the IR is lowered

- **One R1CS variable per IR node.** Each expression node becomes a witness
  variable. `Mul` adds a genuine quadratic gate `a·b = c`. `+`, `-` and unary `-`
  are constrained against the constant one.
- **Equality and zero constraints** become linear gates.
- **Range checks.** Each named input is proven to fit its declared type by
  bit decomposition. A `u8` input is proven to lie in `[0, 2^8)`, and an `i64`
  input in `[-2^63, 2^63)`. The bound is capped by `ArkworksParams::range_bits`
  (default 64). Each `NonNegative` constraint is proven to lie in
  `[0, 2^range_bits)`.
- **Two lines of defense.** Witnesses are checked against the IR by
  `tpt_axiom_zk::witness` before proving, and arkworks' own
  `cs.is_satisfied()` check runs as a second line of defense.

## Integer semantics

As in the halo2 backend, witnesses are validated with exact `i128` arithmetic,
and circuits whose intermediates could approach the ~254-bit scalar field are
rejected by `ConstraintSystem::validate`. A field image therefore cannot wrap
past the integer semantics. The helpers `encode_scalar`, `encode_u64` and
`encode_i128` convert Rust integers to field elements with the right sign
handling.

## Trusted setup

Groth16 uses a **circuit-specific** setup. `generate_keys` samples fresh
randomness for each circuit, and whoever knows that randomness can forge proofs
for that circuit. For anything beyond development and experiments:

- Run the setup as a multi-party ceremony, or use an existing ceremony's
  parameters where they apply to your circuit.
- Treat the proving key as secret material and the verifying key as public.
- Re-run the setup whenever the IR changes. A key generated for one circuit does
  not verify proofs for another.

The root README and [SECURITY.md](../../SECURITY.md) describe this in more
detail.

## Serialization

Unlike halo2 0.3, arkworks exposes canonical serialization for proving keys,
verifying keys and proofs:

- `to_bytes` writes the compressed form, and `from_bytes` reads it. `from_bytes`
  refuses trailing bytes rather than accepting a prefix of a truncated or
  concatenated artifact.
- `ArkworksProof` implements `PartialEq`, so envelope round trips can be
  compared directly.
- `encode_proof` and `decode_proof` let a claim travel through
  `tpt_axiom_zk::ProofEnvelope` as JSON.

See `tests/proofs.rs::keys_and_proofs_roundtrip_through_bytes`.

## API overview

| Item | Purpose |
| --- | --- |
| `ArkworksBackend` | The `ZkBackend` implementation (unit struct). |
| `ArkworksCircuit` | A compiled R1CS circuit, produced by `compile`. |
| `ArkworksParams` | `range_bits`, carried in the backend `params` bytes. |
| `ArkworksProof` | The Groth16 proof (`Proof<Bls12_381>`). |
| `ArkworksError` | Error type for every backend operation. |
| `to_bytes` / `from_bytes` | Canonical serialization for keys and proofs. |
| `encode_scalar`, `encode_u64`, `encode_i128` | Field-encoding helpers. |
| `circuit` | The R1CS lowering module. |
| `WitnessError` | Re-exported from `tpt-axiom-zk`. |

The crate re-exports `ark_bls12_381`, `ark_ec`, `ark_ff`, `ark_groth16`,
`ark_serialize`, `tpt_axiom_ir` and `tpt_axiom_zk`, so downstream code can use
the exact versions this adapter was built against.

## Testing

```sh
cargo test -p tpt-axiom-backend-arkworks
```

- `tests/proofs.rs` runs real Groth16 key generation, proving and verification,
  the rejection paths, and the serialization round trips. Its test circuits are
  defined with the real `#[zk_provable]` macro.
- `tests/conformance.rs` runs the shared conformance suite from `tpt-axiom-zk`,
  so this backend gets the same checks as the halo2 backend.

## Benchmarks

```sh
cargo bench -p tpt-axiom-backend-arkworks
```

The criterion benchmark times compile, keygen, prove and verify for the shared
`prove_balance_transfer` circuit, which lowers to 264 R1CS constraints. The
scenario IDs match those in `tpt-axiom-backend-halo2`.

## Status and limitations

- Proofs are real and verified in tests. The adapter has not been independently
  audited.
- The per-circuit setup is development-grade unless you run a ceremony, as
  described above.
- Nonlinear operations beyond what the IR lowers are not yet available as
  gadgets.

## License

Dual-licensed under [MIT](../../LICENSE-MIT) or [Apache-2.0](../../LICENSE-APACHE), at your option.
