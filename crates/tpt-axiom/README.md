# tpt-axiom

Probabilistic logic and native zero-knowledge state for Rust — the umbrella
crate re-exporting the whole `tpt-axiom` ecosystem behind a single
`use tpt_axiom::prelude::*;`.

This crate has little logic of its own: it re-exports `tpt-axiom-core`,
`tpt-axiom-ir`, `tpt-axiom-macros` and `tpt-axiom-zk`, adds the `audit` module,
and defines the `prelude`. Depend on this crate unless you specifically need one
sub-crate in isolation (e.g. implementing a new ZK backend adapter).

## Feature flags

Everything beyond the core types is opt-in, so a plain `tpt-axiom` build stays
light:

| Feature     | Adds                                                              |
| ----------- | ----------------------------------------------------------------- |
| `verify`    | `tpt-axiom-verify`: polynomial-identity circuit and variance checks |
| `interop`   | `tpt-axiom-interop`: Augur conversions and external-engine interfaces |
| `halo2`     | `tpt-axiom-backend-halo2`, a real halo2 (IPA/Vesta) prover        |
| `arkworks`  | `tpt-axiom-backend-arkworks`, a real Groth16 (BLS12-381) prover   |

```toml
tpt-axiom = { version = "0.1", features = ["halo2"] }
```

## Probabilistic types

```rust
use tpt_axiom::prelude::*;

let pos: Fuzzy<f64> = Fuzzy::new(10.5, 0.5);
let vel: Fuzzy<f64> = Fuzzy::new(2.0, 0.1);
let dt = 0.2_f64;

let next_pos = pos + vel * dt; // uncertainty propagates automatically
assert!((next_pos.mean() - 10.9).abs() < 1e-9);
```

## Zero-knowledge state

```rust
use tpt_axiom::prelude::*;

#[zk_provable(backend = "halo2")]
fn prove_balance_transfer(
    #[public] sender_balance: u64,
    #[public] receiver_balance: u64,
    #[secret] amount: u64,
) {
    assert!(sender_balance >= amount);
}

let circuit = ProveBalanceTransfer;
let ir = circuit.build();
assert_eq!(ir.num_public(), 2);
```

## Audit trail

`audit::ProofCarriedDecision` bundles a `DecisionRecord` with the proof that
justifies it, for any `ZkBackend` (the integration tests use halo2). An auditor re-verifies the
proof against their own copy of the circuit, so a weakened circuit is refused
rather than passed. The proof attests the statement. The threshold policy that
turned a score into a decision remains the caller's.

See [`examples/kalman_filter.rs`](examples/kalman_filter.rs) for a worked
sensor-fusion example, and the workspace [README](../../README.md) /
[ARCHITECTURE.md](../../ARCHITECTURE.md) for how the sub-crates fit together.

## License

Dual-licensed under [MIT](../../LICENSE-MIT) or [Apache-2.0](../../LICENSE-APACHE), at your option.
